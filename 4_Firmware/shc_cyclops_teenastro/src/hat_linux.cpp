// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/hat_linux.cpp, the HAT on the Pi: spidev and the GPIO character device
// AUTHOR: engineer
// DATE: 2026-10-16 (the v2 interface whatever the toolchain's headers: 2026-10-16, #109; the HAT's devices, constants, no option: 2026-10-19, #273)
// STATUS: active
//
// The screen on SPI0, chip select CE0 (/dev/spidev0.0: the kernel drives GPIO 8), DC and RST on
// GPIO 24 and 25; the joystick on GPIO 5, 6, 13, 19 and 26, inputs with the Pi's internal pull-up
// (the HAT has none: its keys short the line to ground). Through the Linux kernel's own interfaces,
// <linux/spi/spidev.h> and the GPIO character device v2 (kernel 5.10 and later, which carries the
// bias; src/gpio_v2.h when the toolchain's <linux/gpio.h> predates it): no library beyond the C
// library. Every line requested is one of
// hat::lines(); any other is refused, logged, and never touched.
//
// A screen it cannot drive as it should stays dark, and the journal says why, once: better a dark
// screen than one that shows a wrong position (#392).
//   - The SPI device opened but not configured (its mode, its word size, its clock refused): it is
//     closed and spiOpen() fails, as when it cannot be opened; the screen is never driven in the
//     mode the device was left in.
//   - DC or RST not driven (GPIO_V2_LINE_SET_VALUES refused): the SH1106 would take commands for
//     data and garble. Said once; nothing more is sent to the screen, and it is switched off as far
//     as the other line allows (RST held low, which resets the panel off, if DC failed; the display
//     off command, 0xae, if RST failed).
//
// Built and compiled on the host (the tests choose the simulated HAT; tests/hat_tests.cpp drives
// this backend on devices that refuse its requests); run on the card with the image ticket. The Pi
// needs SPI enabled (dtparam=spi=on) and the program read-write access to
// /dev/spidev0.0 and /dev/gpiochip0 (hat.h: SPI_DEVICE and GPIO_CHIP, the HAT's wiring, not options).

#include "gpio_v2.h"
#include "hat.h"
#include "journal.h"

#include <cerrno>
#include <cstdio>
#include <cstring>
#include <fcntl.h>
#include <linux/spi/spidev.h>
#include <map>
#include <sys/ioctl.h>
#include <unistd.h>

namespace hat
{

namespace
{

class LinuxHat : public Backend
{
    public:
        LinuxHat(const char *spiDevice, const char *gpioChip) : m_spiDevice(spiDevice), m_gpioChip(gpioChip) {}

        ~LinuxHat() override
        {
            for (auto &kv : m_lines)
                if (kv.second >= 0)
                    ::close(kv.second);
            if (m_chip >= 0)
                ::close(m_chip);
            if (m_spi >= 0)
                ::close(m_spi);
        }

        const char *name() const override
        {
            return "linux";
        }

        bool spiOpen(uint32_t clockHz, uint8_t mode) override
        {
            if (m_spi >= 0)
                return true;
            m_spi = ::open(m_spiDevice.c_str(), O_RDWR | O_CLOEXEC);
            if (m_spi < 0)
            {
                journal::err("shc: hat: cannot open %s: %s; the screen stays dark", m_spiDevice.c_str(),
                     std::strerror(errno));
                return false;
            }
            uint8_t bits = 8;
            m_clockHz = clockHz;
            const char *step = ioctl(m_spi, SPI_IOC_WR_MODE, &mode) < 0 ? "its mode" :
                               ioctl(m_spi, SPI_IOC_WR_BITS_PER_WORD, &bits) < 0 ? "its word size" :
                               ioctl(m_spi, SPI_IOC_WR_MAX_SPEED_HZ, &m_clockHz) < 0 ? "its clock" : nullptr;
            if (step != nullptr)
            {
                journal::err("shc: hat: cannot configure %s (%s, SPI mode %u, %u Hz): %s; the screen stays dark",
                             m_spiDevice.c_str(), step, mode, m_clockHz, std::strerror(errno));
                ::close(m_spi);
                m_spi = -1;
                return false;
            }
            journal::out("shc: hat: screen on %s, SPI mode %u, %u Hz", m_spiDevice.c_str(), mode, m_clockHz);
            return true;
        }

        void setDc(bool high) override
        {
            writeLine(pin::DC, high);
        }

        void setReset(bool high) override
        {
            writeLine(pin::RST, high);
        }

        void spiWrite(const uint8_t *bytes, std::size_t count) override
        {
            if (m_spi < 0 || m_dark)
                return;
            // spidev's default transfer limit is 4096 bytes; a U8g2 transfer is a page, 132 at most.
            while (count > 0)
            {
                const std::size_t n = count > 4096 ? 4096 : count;
                struct spi_ioc_transfer tr {};
                tr.tx_buf = reinterpret_cast<unsigned long>(bytes);
                tr.len = static_cast<uint32_t>(n);
                tr.speed_hz = m_clockHz;
                tr.bits_per_word = 8;
                if (ioctl(m_spi, SPI_IOC_MESSAGE(1), &tr) < 0 && !m_spiFailed)
                {
                    m_spiFailed = true;
                    journal::err("shc: hat: SPI write: %s", std::strerror(errno));
                }
                bytes += n;
                count -= n;
            }
        }

        void inputMode(int gpio, bool pullUp) override
        {
            request(gpio, false, pullUp);
        }

        int read(int gpio) override
        {
            auto it = m_lines.find(gpio);
            // A line not obtained reads as released (the pull-up's level): no phantom press.
            if (it == m_lines.end() || it->second < 0)
                return 1;
            struct gpio_v2_line_values values {};
            values.mask = 1;
            if (ioctl(it->second, GPIO_V2_LINE_GET_VALUES_IOCTL, &values) < 0)
                return 1;
            return (values.bits & 1) ? 1 : 0;
        }

    private:
        const Line *allowed(int gpio, bool output, bool pullUp)
        {
            static const std::vector<Line> table = lines();
            for (const auto &line : table)
                if (line.gpio == gpio && line.output == output && line.pullUp == pullUp)
                    return &line;
            return nullptr;
        }

        int request(int gpio, bool output, bool pullUp)
        {
            auto it = m_lines.find(gpio);
            if (it != m_lines.end())
                return it->second;
            int fd = -1;
            if (allowed(gpio, output, pullUp) == nullptr)
            {
                journal::err("shc: hat: GPIO %d (%s%s) is not one of the HAT's lines: refused", gpio,
                     output ? "output" : "input", pullUp ? ", pull-up" : "");
            }
            else if (openChip())
            {
                struct gpio_v2_line_request req {};
                req.offsets[0] = static_cast<uint32_t>(gpio);
                req.num_lines = 1;
                std::snprintf(req.consumer, sizeof(req.consumer), "cyclops-shc");
                if (output)
                {
                    req.config.flags = GPIO_V2_LINE_FLAG_OUTPUT;
                    // Both outputs start high: RST released, DC on data.
                    req.config.num_attrs = 1;
                    req.config.attrs[0].attr.id = GPIO_V2_LINE_ATTR_ID_OUTPUT_VALUES;
                    req.config.attrs[0].attr.values = 1;
                    req.config.attrs[0].mask = 1;
                }
                else
                {
                    req.config.flags = GPIO_V2_LINE_FLAG_INPUT | (pullUp ? GPIO_V2_LINE_FLAG_BIAS_PULL_UP : 0);
                }
                if (ioctl(m_chip, GPIO_V2_GET_LINE_IOCTL, &req) < 0)
                    journal::err("shc: hat: requesting GPIO %d on %s: %s", gpio, m_gpioChip.c_str(),
                         std::strerror(errno));
                else
                    fd = req.fd;
            }
            m_lines[gpio] = fd;
            return fd;
        }

        void writeLine(int gpio, bool high)
        {
            if (m_dark)
                return;
            const int fd = request(gpio, true, false);
            if (fd < 0)
                return;
            if (setLine(fd, high))
                return;
            journal::err("shc: hat: cannot drive GPIO %d (%s) %s: %s; the screen is switched off, nothing more is sent "
                         "to it", gpio, gpio == pin::DC ? "DC" : "RST", high ? "high" : "low", std::strerror(errno));
            m_dark = true;
            darken(gpio);
        }

        static bool setLine(int fd, bool high)
        {
            struct gpio_v2_line_values values {};
            values.mask = 1;
            values.bits = high ? 1 : 0;
            return ioctl(fd, GPIO_V2_LINE_SET_VALUES_IOCTL, &values) == 0;
        }

        /// Switches the panel off with the line that did not fail: RST held low (the SH1106 in
        /// reset, its display off), or DC low and the display-off command. Best effort: a failure
        /// here leaves nothing else to try.
        void darken(int failed)
        {
            const int other = failed == pin::DC ? pin::RST : pin::DC;
            auto it = m_lines.find(other);
            if (it == m_lines.end() || it->second < 0)
                return;
            if (failed == pin::DC)
            {
                setLine(it->second, false);
                return;
            }
            if (m_spi < 0 || !setLine(it->second, false))
                return;
            uint8_t off = 0xae;
            struct spi_ioc_transfer tr {};
            tr.tx_buf = reinterpret_cast<unsigned long>(&off);
            tr.len = 1;
            tr.speed_hz = m_clockHz;
            tr.bits_per_word = 8;
            ioctl(m_spi, SPI_IOC_MESSAGE(1), &tr);
        }

        bool openChip()
        {
            if (m_chip >= 0)
                return true;
            if (m_chipFailed)
                return false;
            m_chip = ::open(m_gpioChip.c_str(), O_RDWR | O_CLOEXEC);
            if (m_chip < 0)
            {
                m_chipFailed = true;
                journal::err("shc: hat: cannot open %s: %s; no keys, no screen reset", m_gpioChip.c_str(),
                     std::strerror(errno));
                return false;
            }
            return true;
        }

        std::string m_spiDevice;
        std::string m_gpioChip;
        int m_spi {-1};
        uint32_t m_clockHz {0};
        bool m_spiFailed {false};
        bool m_dark {false};
        int m_chip {-1};
        bool m_chipFailed {false};
        std::map<int, int> m_lines;
};

} // namespace

std::unique_ptr<Backend> makeLinux()
{
    return makeLinuxOn(SPI_DEVICE, GPIO_CHIP);
}

std::unique_ptr<Backend> makeLinuxOn(const char *spiDevice, const char *gpioChip)
{
    return std::unique_ptr<Backend>(new LinuxHat(spiDevice, gpioChip));
}

} // namespace hat
