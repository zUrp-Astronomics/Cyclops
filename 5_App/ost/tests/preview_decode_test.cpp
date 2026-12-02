// A frame decoded without its preview keeps what the modules' cores read (L12.1): the same FITS frame,
// mono then colour (an RGGB Bayer frame), handed to fileio::loadBlob() as a module's INDI client hands
// it, decoded with the preview (fileio's default) and without (setPreview(false)). Both must give the
// same header records, the same buffer, debayered for the colour frame, byte for byte, and the same
// statistics (min, max, median, mean, stddev and SNR per channel, dimensions, channels, data type);
// without the preview, no histogram (ImgStats()) and a null QImage, with it both, and a fileio that
// decoded a frame with its preview keeps neither of them once it decodes one without. Built against
// OST's libs/fileio.h and libostbasemodule by run.sh; exit 0 when it holds, 1 when it does not, with a
// `preview_decode: FAILED` line for each difference.
#include <fileio.h>

#include <QCoreApplication>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

namespace
{

int failures = 0;

void fail(const std::string &frame, const std::string &what)
{
    std::printf("preview_decode: FAILED %s: %s\n", frame.c_str(), what.c_str());
    failures++;
}

// One 80-character FITS card.
std::string card(const std::string &key, const std::string &value)
{
    std::string c = key;
    c.resize(8, ' ');
    if (!value.empty())
        c += "= " + std::string(20 > value.size() && value[0] != '\'' ? 20 - value.size() : 0, ' ') + value;
    c.resize(80, ' ');
    return c;
}

// A 16-bit unsigned FITS frame (BITPIX 16, BZERO 32768), its keywords after the mandatory ones.
std::vector<char> fitsFrame(int width, int height, const std::vector<uint16_t> &pixels,
                            const std::vector<std::pair<std::string, std::string>> &keywords)
{
    std::string header = card("SIMPLE", "T") + card("BITPIX", "16") + card("NAXIS", "2")
                         + card("NAXIS1", std::to_string(width)) + card("NAXIS2", std::to_string(height))
                         + card("BZERO", "32768") + card("BSCALE", "1");
    for (const auto &k : keywords)
        header += card(k.first, k.second);
    header += card("END", "");
    header.resize((header.size() + 2879) / 2880 * 2880, ' ');
    std::vector<char> bytes(header.begin(), header.end());
    for (uint16_t v : pixels)
    {
        const int16_t s = static_cast<int16_t>(static_cast<int32_t>(v) - 32768);
        bytes.push_back(static_cast<char>((static_cast<uint16_t>(s) >> 8) & 0xff));
        bytes.push_back(static_cast<char>(static_cast<uint16_t>(s) & 0xff));
    }
    bytes.resize((bytes.size() + 2879) / 2880 * 2880, 0);
    return bytes;
}

// A sky with a gradient and a few stars; on a Bayer frame each site of the RGGB pattern scaled by its
// colour, so that the debayered channels differ.
std::vector<uint16_t> skyPixels(int width, int height, bool bayer)
{
    const double stars[][3] = {{12.3, 9.7, 9000}, {40.6, 30.2, 15000}, {52.1, 12.8, 6000}, {20.4, 38.9, 11000}};
    std::vector<uint16_t> pixels(width * height);
    for (int y = 0; y < height; y++)
        for (int x = 0; x < width; x++)
        {
            double v = 1000 + 7 * x + 3 * y + ((x * 31 + y * 17) % 23);
            for (const auto &s : stars)
                v += s[2] * std::exp(-((x - s[0]) * (x - s[0]) + (y - s[1]) * (y - s[1])) / (2 * 1.6 * 1.6));
            if (bayer)
                v *= (y % 2 == 0) ? (x % 2 == 0 ? 1.5 : 1.0) : (x % 2 == 0 ? 1.0 : 0.6);
            pixels[y * width + x] = static_cast<uint16_t>(std::min(v, 65535.0));
        }
    return pixels;
}

// The frame as a camera's BLOB, as a module's INDI client receives it (the memory malloc'd: libindi
// may free it with its property).
INDI::PropertyBlob blobOf(const std::vector<char> &bytes)
{
    INDI::PropertyBlob blob{1};
    void *data = std::malloc(bytes.size());
    std::memcpy(data, bytes.data(), bytes.size());
    blob[0].setBlob(data);
    blob[0].setBlobLen(static_cast<int>(bytes.size()));
    blob[0].setSize(static_cast<int>(bytes.size()));
    blob[0].setFormat(".fits");
    return blob;
}

bool histogramEmpty(fileio &image)
{
    OST::ImgData d = image.ImgStats();
    for (int c = 0; c < 3; c++)
        if (!d.histogram[c].isEmpty())
            return false;
    return true;
}

void compare(const std::string &frame, const std::vector<char> &bytes, int wantChannels)
{
    INDI::PropertyBlob blob = blobOf(bytes);
    fileio with, without;
    without.setPreview(false);
    if (!with.loadBlob(blob, 64) || !without.loadBlob(blob, 64))
    {
        fail(frame, "loadBlob() failed");
        return;
    }
    const FITSImage::Statistic a = with.getStats(), b = without.getStats();
    if (a.channels != wantChannels)
        fail(frame, "the preview on, " + std::to_string(a.channels) + " channel(s), not "
             + std::to_string(wantChannels));
    if (a.width != b.width || a.height != b.height || a.channels != b.channels || a.ndim != b.ndim
            || a.dataType != b.dataType || a.bytesPerPixel != b.bytesPerPixel
            || a.samples_per_channel != b.samples_per_channel)
        fail(frame, "the dimensions differ: " + std::to_string(a.width) + "x" + std::to_string(a.height) + "x"
             + std::to_string(a.channels) + " against " + std::to_string(b.width) + "x" + std::to_string(b.height)
             + "x" + std::to_string(b.channels));
    for (int c = 0; c < a.channels && c < 3; c++)
    {
        const double got[] = {b.min[c], b.max[c], b.median[c], b.mean[c], b.stddev[c]};
        const double want[] = {a.min[c], a.max[c], a.median[c], a.mean[c], a.stddev[c]};
        const char *names[] = {"min", "max", "median", "mean", "stddev"};
        for (int k = 0; k < 5; k++)
            if (got[k] != want[k])
                fail(frame, std::string("channel ") + std::to_string(c) + ": " + names[k] + " " + std::to_string(got[k])
                     + " without the preview, " + std::to_string(want[k]) + " with it");
    }
    if (a.SNR != b.SNR && !(std::isnan(a.SNR) && std::isnan(b.SNR)))
        fail(frame, "the SNR differs");
    const size_t size = static_cast<size_t>(a.samples_per_channel) * a.channels * a.bytesPerPixel;
    const size_t sizeWithout = static_cast<size_t>(b.samples_per_channel) * b.channels * b.bytesPerPixel;
    if (size != sizeWithout || std::memcmp(with.getImageBuffer(), without.getImageBuffer(), size) != 0)
        fail(frame, "the buffers differ");
    const QList<fileio::Record> &ra = with.getRecords(), &rb = without.getRecords();
    bool same = ra.size() == rb.size() && !ra.isEmpty();
    for (int i = 0; same && i < ra.size(); i++)
        same = ra[i].key == rb[i].key && ra[i].value == rb[i].value && ra[i].comment == rb[i].comment;
    if (!same)
        fail(frame, "the header records differ (" + std::to_string(ra.size()) + " with the preview, "
             + std::to_string(rb.size()) + " without)");
    if (histogramEmpty(with) || with.getRawQImage().isNull())
        fail(frame, "the preview on, no histogram or no QImage");
    if (!histogramEmpty(without))
        fail(frame, "the preview off, a histogram");
    if (!without.getRawQImage().isNull())
        fail(frame, "the preview off, a QImage");
    if (without.hasPreview() || !with.hasPreview())
        fail(frame, "hasPreview() does not say how the frame was decoded");

    // A fileio that decoded a frame with its preview, then one without: neither its histogram nor its
    // QImage is left of the first.
    with.setPreview(false);
    if (!with.loadBlob(blob, 64))
        fail(frame, "loadBlob() failed, again");
    else if (!histogramEmpty(with) || !with.getRawQImage().isNull())
        fail(frame, "decoded again without its preview, the histogram or the QImage of the frame before is left");

    std::printf("preview_decode: %s, %dx%dx%d: with and without the preview, the same %lld header records, "
                "buffer (%zu bytes) and statistics (channel 0: min %g, max %g, median %g, mean %g, stddev %g); "
                "without, no histogram and a null QImage\n",
                frame.c_str(), a.width, a.height, a.channels, static_cast<long long>(ra.size()), size, a.min[0],
                a.max[0], a.median[0], a.mean[0], a.stddev[0]);
}

} // namespace

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    const int width = 64, height = 48;
    compare("mono", fitsFrame(width, height, skyPixels(width, height, false), {{"EXPTIME", "1.0"}}), 1);
    compare("bayer", fitsFrame(width, height, skyPixels(width, height, true),
                               {{"EXPTIME", "1.0"}, {"BAYERPAT", "'RGGB    '"}, {"XBAYROFF", "0"}, {"YBAYROFF", "0"}}), 3);
    if (failures)
        return 1;
    std::printf("preview_decode: ok\n");
    return 0;
}
