// An element's value written on one thread and read on another, as libindi's thread writes it (an
// INDI callback, IndiModule's updateProperty) while the main thread reads it for a dump: an
// ElementImg, whose ImgData holds strings, and an ElementString. The writer stamps every field of
// each value with one counter; a read is torn when its fields come from different writes (or a
// string is not one of the writer's). Built against OST's element classes (libostbasemodule) by
// run.sh. Exit 0 when no read is torn in the time given (seconds, the first argument, 5 by
// default), 1 when one is; a crash is a failure too.
#include <elementimg.h>
#include <elementstring.h>

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <thread>

int main(int argc, char **argv)
{
    const int seconds = argc > 1 ? std::atoi(argv[1]) : 5;
    OST::ElementImg img("image", "Image", "1", "");
    OST::ElementString str("text", "Text", "2", "");
    std::atomic<bool> stop{false};
    std::atomic<long> writes{0};

    std::thread writer([&]()
    {
        for (long i = 1; !stop.load(std::memory_order_relaxed); ++i)
        {
            OST::ImgData d;
            const QString n = QString::number(i);
            d.mUrlJpeg = "frame-" + n + ".jpeg";
            d.mUrlFits = "frame-" + n + ".fits";
            d.mUrlThumbnail = "frame-" + n + ".thumb.jpeg";
            d.width = static_cast<uint16_t>(i & 0xffff);
            d.HFRavg = static_cast<double>(i);
            img.setValue(d, false);
            str.setValue("text-" + n, false);
            writes.store(i, std::memory_order_relaxed);
        }
    });

    long reads = 0, torn = 0;
    const auto end = std::chrono::steady_clock::now() + std::chrono::seconds(seconds);
    while (std::chrono::steady_clock::now() < end)
    {
        const OST::ImgData d = img.value();
        const QString s = str.value();
        ++reads;
        if (d.mUrlJpeg.isEmpty())
            continue;  // nothing written yet
        const long i = static_cast<long>(d.HFRavg);
        const QString n = QString::number(i);
        const bool whole = d.mUrlJpeg == "frame-" + n + ".jpeg" && d.mUrlFits == "frame-" + n + ".fits"
                           && d.mUrlThumbnail == "frame-" + n + ".thumb.jpeg" && d.width == static_cast<uint16_t>(i & 0xffff);
        const bool text = s.isEmpty() || (s.startsWith("text-") && s.mid(5).toLong() > 0);
        if (!whole || !text)
        {
            if (torn < 3)
                std::printf("element_race: torn read: %s %s %s width %u HFR %.0f, text %s\n", qPrintable(d.mUrlJpeg),
                            qPrintable(d.mUrlFits), qPrintable(d.mUrlThumbnail), unsigned(d.width), d.HFRavg, qPrintable(s));
            ++torn;
        }
    }
    stop = true;
    writer.join();
    std::printf("element_race: %ld reads on the main thread, %ld writes on the other, in %d s: %ld torn\n",
                reads, writes.load(), seconds, torn);
    std::printf("element_race: %s\n", torn ? "FAILED" : "passed");
    return torn ? 1 : 0;
}
