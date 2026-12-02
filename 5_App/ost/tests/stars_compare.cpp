// The stars OST's modules extract, against StellarSolver's (5_App/ost/README.md, "The stars of the
// extraction"): each FITS frame loaded as a module loads it (fileio, libostindimodule since 74d2dafb), its stars
// extracted with the parameters each module extracts with, by StellarSolver's internal extractor as
// Solver::FindStars() runs it (EXTRACT_WITH_HFR, the internal extractor, the internal solver) and,
// when OST's tree has it (the lot L13), by StarExtractor through the interface the modules use
// (ResetSolver(), FindStars(), successSEP()). One JSON line per frame and parameters, both lists and
// their mean HFR, for ost_bench.py to compare; nothing judged here.
//   stars_compare --focus <threshold>,<minarea>,<deblend %>,<min radius> <frame.fits>...
// The parameters, each named as ost_bench.py names them:
//   default  StellarSolver's first built-in profile, "1-Default": the inspector, the guider, the sequencer;
//   focus    the same, with the focus module's four (Focus::buildStarDetectionParameters(), its
//            `parameters` given by --focus);
//   stacker  the same, initialKeep 50 (SepFrameAligner::detectStars(): kMaxStars × 5), on the frame
//            as floats, as the stacker's alignment gives it.
#include <QGuiApplication>
#include <QEventLoop>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStringList>
#include <cmath>
#include <cstdio>
#include <vector>

#include <fileio.h>
#include <stellarsolver.h>
#if __has_include(<starextractor.h>)
#include <starextractor.h>
#define HAS_STAR_EXTRACTOR 1
#endif

namespace
{

QJsonArray starsJson(const QList<FITSImage::Star> &stars)
{
    QJsonArray list;
    for (const FITSImage::Star &s : stars)
        list.append(QJsonArray{s.x, s.y, s.flux, s.HFR, s.a, s.b, s.theta, s.mag, s.peak, s.numPixels});
    return list;
}

// Solver::ssReadySEP(): the mean HFR (Welford), as the modules publish it before their sampling.
float meanHfr(const QList<FITSImage::Star> &stars)
{
    double mean = 0;
    for (int i = 0; i < stars.size(); i++)
        mean += (stars[i].HFR - mean) / (i + 1);
    return static_cast<float>(mean);
}

// Solver::FindStars(), on a StellarSolver of its own.
QList<FITSImage::Star> reference(const FITSImage::Statistic &stats, const uint8_t *buffer, const SSolver::Parameters &params)
{
    StellarSolver solver;
    solver.loadNewImageBuffer(stats, buffer);
    solver.setParameters(params);
    solver.setProperty("ProcessType", SSolver::EXTRACT_WITH_HFR);
    solver.setProperty("ExtractorType", SSolver::EXTRACTOR_INTERNAL);
    solver.setProperty("SolverType", SSolver::SOLVER_STELLARSOLVER);
    solver.setLogLevel(SSolver::LOG_ALL);
    solver.setSSLogLevel(SSolver::LOG_VERBOSE);
    solver.setProperty("LogToFile", false);
    QEventLoop loop;
    QObject::connect(&solver, &StellarSolver::ready, &loop, &QEventLoop::quit);
    solver.start();
    loop.exec();
    return solver.getStarList();
}

}  // namespace

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    QStringList args = app.arguments().mid(1);
    QStringList focus;
    if (args.size() >= 2 && args[0] == "--focus")
    {
        focus = args[1].split(',');
        args = args.mid(2);
    }
    if (focus.size() != 4 || args.isEmpty())
    {
        std::fprintf(stderr, "usage: stars_compare --focus <threshold>,<minarea>,<deblend %%>,<min radius> <frame.fits>...\n");
        return 2;
    }

    const SSolver::Parameters profile = StellarSolver::getBuiltInProfiles()[0];
    SSolver::Parameters focusParams = profile;
    focusParams.listName = "Focus (tuned)";
    focusParams.threshold_bg_multiple = focus[0].toDouble();
    focusParams.minarea = focus[1].toInt();
    focusParams.deblend_contrast = focus[2].toDouble() / 100.0;
    focusParams.r_min = focus[3].toDouble();
    SSolver::Parameters stackerParams = profile;
    stackerParams.initialKeep = 10 * 5;

#ifdef HAS_STAR_EXTRACTOR
    {
        // StarExtractor's profile against StellarSolver's (Parameters::operator== skips the name).
        StarExtractor extractor;
        SSolver::Parameters own = extractor.stellarSolverProfiles[0];
        QJsonObject line{{"profile_equal", own == profile && own.listName == profile.listName}};
        std::printf("%s\n", QJsonDocument(line).toJson(QJsonDocument::Compact).constData());
    }
#endif

    int status = 0;
    for (const QString &path : args)
    {
        fileio image;
        if (!image.loadImage(path, false))
        {
            std::fprintf(stderr, "stars_compare: %s: not loaded\n", qPrintable(path));
            status = 1;
            continue;
        }
        FITSImage::Statistic stats = image.getStats();
        uint8_t *buffer = image.getImageBuffer();

        // The stacker's input: the frame's first channel as floats.
        FITSImage::Statistic floatStats = stats;
        std::vector<float> floats(size_t(stats.width) * stats.height);
        for (size_t i = 0; i < floats.size(); i++)
        {
            switch (stats.dataType)
            {
                case TBYTE: floats[i] = buffer[i]; break;
                case TUSHORT: floats[i] = reinterpret_cast<const uint16_t *>(buffer)[i]; break;
                case TSHORT: floats[i] = reinterpret_cast<const int16_t *>(buffer)[i]; break;
                case TFLOAT: floats[i] = reinterpret_cast<const float *>(buffer)[i]; break;
                default: floats[i] = 0;
            }
        }
        floatStats.channels = 1;
        floatStats.ndim = 2;
        floatStats.samples_per_channel = uint32_t(stats.width) * stats.height;
        floatStats.bytesPerPixel = sizeof(float);
        floatStats.dataType = TFLOAT;

        const struct
        {
            const char *name;
            SSolver::Parameters params;
            const FITSImage::Statistic &stats;
            const uint8_t *buffer;
        } cases[] =
        {
            {"default", profile, stats, buffer},
            {"focus", focusParams, stats, buffer},
            {"stacker", stackerParams, floatStats, reinterpret_cast<const uint8_t *>(floats.data())},
        };
        for (const auto &c : cases)
        {
            const QList<FITSImage::Star> ref = reference(c.stats, c.buffer, c.params);
            QJsonObject line{{"frame", path}, {"params", c.name}, {"width", stats.width}, {"height", stats.height},
                {"data_type", int(stats.dataType)}, {"reference", starsJson(ref)}, {"reference_hfravg", meanHfr(ref)}};
#ifdef HAS_STAR_EXTRACTOR
            StarExtractor extractor;
            FITSImage::Statistic s = c.stats;
            extractor.ResetSolver(s, const_cast<uint8_t *>(c.buffer));
            QEventLoop loop;
            QObject::connect(&extractor, &StarExtractor::successSEP, &loop, &QEventLoop::quit);
            extractor.FindStars(c.params);
            loop.exec();
            line["extractor"] = starsJson(extractor.stars);
            line["extractor_hfravg"] = extractor.HFRavg;
#endif
            std::printf("%s\n", QJsonDocument(line).toJson(QJsonDocument::Compact).constData());
            std::fflush(stdout);
        }
    }
    return status;
}
