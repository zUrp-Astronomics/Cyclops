// What a module's process sends to its solver's process without StellarSolver's library (the lot L13,
// L13.8): the parameters of an extraction or a solve, and the profiles they are picked from.
//
// - The parameters: IndiModule's findStars() and solveField() write them with convertToMap(), which
//   libostindimodule.so defines itself, StellarSolver's parameters.cpp compiled into it, while
//   ostsolverhost reads them with libstellarsolver6.so's convertFromMap(). The core's convertToMap() and
//   the library's, each found in its own library (dlsym on each one's handle: two definitions, the core's
//   not the library's), must write the same JSON, byte for byte, on each built-in profile and on
//   parameters whose every field is off its default, and the library's convertFromMap() must read back
//   what the core wrote.
// - The profiles: SolverProfiles::builtIn() (libs/solverprofiles.h) must be the library's
//   StellarSolver::getBuiltInProfiles(), as many, in the same order, each the same profile: its name, its
//   description and every field (Parameters::operator==, inflags), and the same JSON.
//
// Built by run.sh against OST's headers and libstellarsolver6, libostindimodule.so loaded at run time;
// exit 0 when it holds, 1 when it does not, with a `solver_parameters: FAILED` line for each difference.
#include <solverprofiles.h>
#include <stellarsolver.h>

#include <QCoreApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <cstdio>
#include <dlfcn.h>
#include <string>

namespace
{

int failures = 0;

void fail(const std::string &what)
{
    std::printf("solver_parameters: FAILED %s\n", what.c_str());
    failures++;
}

using ToMap = QMap<QString, QVariant> (*)(const SSolver::Parameters &);

QByteArray json(ToMap toMap, const SSolver::Parameters &p)
{
    return QJsonDocument(QJsonObject::fromVariantMap(toMap(p))).toJson(QJsonDocument::Compact);
}

// Every field of the parameters off its default, each to a value of its own.
SSolver::Parameters offDefaults()
{
    SSolver::Parameters p;
    p.listName = "off-defaults";
    p.description = "every field off its default";
    p.apertureShape = SSolver::SHAPE_ELLIPSE;
    p.kron_fact = 3.25;
    p.subpix = 7;
    p.r_min = 4.75;
    p.magzero = 21.5;
    p.minarea = 13;
    p.deblend_thresh = 17;
    p.deblend_contrast = 0.0125;
    p.clean = 0;
    p.clean_param = 1.375;
    p.convFilterType = SSolver::CONV_MEXICAN_HAT;
    p.fwhm = 3.5;
    p.partition = false;
    p.threshold_offset = 0.625;
    p.threshold_bg_multiple = 2.875;
    p.maxSize = 9.5;
    p.minSize = 1.25;
    p.maxEllipse = 1.75;
    p.initialKeep = 321;
    p.keepNum = 45;
    p.removeBrightest = 2.5;
    p.removeDimmest = 12.5;
    p.saturationLimit = 87.5;
    p.multiAlgorithm = SSolver::MULTI_DEPTHS;
    p.inParallel = false;
    p.solverTimeLimit = 77;
    p.minwidth = 0.35;
    p.maxwidth = 12.5;
    p.resort = false;
    p.autoDownsample = false;
    p.downsample = 3;
    p.search_radius = 7.5;
    p.logratio_tosolve = 19.5;
    p.logratio_tokeep = 18.25;
    p.logratio_totune = 12.75;
    return p;
}

// The library `path` loaded (it is already: the library this program links, or its symlink), RTLD_NOW.
void *loaded(const char *path)
{
    void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!handle)
        fail(std::string(path) + " not loaded: " + (dlerror() ?: ""));
    return handle;
}

} // namespace

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);

    // convertToMap()'s name, and the library it is taken from, as this program, which links
    // libstellarsolver6 and not the core, binds it; then each library's own, from each one's handle:
    // dlsym looks in libostindimodule.so before what it links.
    Dl_info info{};
    if (!dladdr(reinterpret_cast<void *>(&SSolver::Parameters::convertToMap), &info) || !info.dli_sname)
    {
        fail("convertToMap() not found in this program");
        return 1;
    }
    const std::string name = info.dli_sname;
    void *library = loaded("libstellarsolver6.so");
    void *core = loaded("libostindimodule.so");
    if (!library || !core)
        return 1;
    auto libraryToMap = reinterpret_cast<ToMap>(dlsym(library, name.c_str()));
    auto coreToMap = reinterpret_cast<ToMap>(dlsym(core, name.c_str()));
    if (!libraryToMap)
        fail("libstellarsolver6 does not define " + name);
    if (!coreToMap)
        fail("libostindimodule.so does not define " + name);
    if (!libraryToMap || !coreToMap)
        return 1;
    Dl_info where{};
    const std::string coreFile = "/libostindimodule.so";
    const std::string found = dladdr(reinterpret_cast<void *>(coreToMap), &where) && where.dli_fname ? where.dli_fname : "";
    if (coreToMap == libraryToMap || found.size() < coreFile.size()
        || found.compare(found.size() - coreFile.size(), coreFile.size(), coreFile) != 0)
        fail("libostindimodule.so's convertToMap() is " + (found.empty() ? std::string("nowhere") : found)
             + "'s: the core does not define its own, it links StellarSolver's");

    const QList<SSolver::Parameters> reference = StellarSolver::getBuiltInProfiles();
    const QList<SSolver::Parameters> profiles = SolverProfiles::builtIn();
    if (profiles.size() != reference.size())
        fail("SolverProfiles::builtIn() gives " + std::to_string(profiles.size()) + " profiles, StellarSolver "
             + std::to_string(reference.size()));

    for (int i = 0; i < reference.size() && i < profiles.size(); i++)
    {
        SSolver::Parameters ours = profiles[i];
        SSolver::Parameters theirs = reference[i];
        const std::string label = std::to_string(i) + " (" + theirs.listName.toStdString() + ")";
        if (ours.listName != theirs.listName || ours.description != theirs.description)
            fail("profile " + label + ": named " + ours.listName.toStdString() + ", described \""
                 + ours.description.toStdString() + "\"");
        if (!(ours == theirs) || ours.inflags != theirs.inflags)
            fail("profile " + label + ": a field differs from StellarSolver's");
        if (json(libraryToMap, ours) != json(libraryToMap, theirs))
            fail("profile " + label + ": its JSON differs from StellarSolver's: " + json(libraryToMap, ours).toStdString());
    }

    QList<SSolver::Parameters> written = reference;
    written.append(offDefaults());
    for (const SSolver::Parameters &p : written)
    {
        const QByteArray ours = json(coreToMap, p), theirs = json(libraryToMap, p);
        if (ours != theirs)
            fail("the parameters " + p.listName.toStdString() + ": the core writes " + ours.toStdString()
                 + ", StellarSolver " + theirs.toStdString());
        SSolver::Parameters back = SSolver::Parameters::convertFromMap(QJsonDocument::fromJson(ours).object().toVariantMap());
        SSolver::Parameters sent = p;
        if (!(back == sent) || back.listName != sent.listName || back.description != sent.description)
            fail("the parameters " + p.listName.toStdString() + ": StellarSolver does not read back what the core wrote");
    }

    std::printf("solver_parameters: %s (%lld profiles, %lld parameters written)\n", failures ? "FAILED" : "passed",
                static_cast<long long>(profiles.size()), static_cast<long long>(written.size()));
    return failures ? 1 : 0;
}
