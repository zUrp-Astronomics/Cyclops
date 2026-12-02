#include "maxexposure.h"
#include "version.cc"
#include <cmath>

Maxexposure *initialize(QString name, QString label, QString profile, QVariantMap availableModuleLibs)
{
    Maxexposure *basemodule = new Maxexposure(name, label, profile, availableModuleLibs);
    return basemodule;
}

Maxexposure::Maxexposure(QString name, QString label, QString profile, QVariantMap availableModuleLibs)
    : IndiModule(name, label, profile, availableModuleLibs)
{
    loadOstPropertiesFromFile(":maxexposure.json");

    setMetadata("thisGithash", QString::fromStdString(Version::GIT_SHA1));
    setMetadata("thisGitdate", QString::fromStdString(Version::GIT_DATE));
    setMetadata("thisGitmessage", QString::fromStdString(Version::GIT_COMMIT_SUBJECT));
    setMetadata("description", "Maxexposure module: longest exposure before stars trail (rule of 500)");
    setMetadata("thisversion", QString::fromStdString(Version::GIT_TAG));

    // This module takes no role, so it has to ask for "signals" itself.
    giveMeAState();
}

Maxexposure::~Maxexposure()
{
}

void Maxexposure::onExternalEvent(OST::ExtEvent event)
{
    // The base has already applied the write, for SV as for SA: the stored button is the request,
    // and a write of false does not start anything.
    if ((event.ev == OST::ExtEvType::SV || event.ev == OST::ExtEvType::SA)
            && event.prpkey == "actions" && getBool("actions", "compute"))
    {
        compute();
    }
}

void Maxexposure::compute()
{
    const double focal = getFloat("parms", "focal");

    // A string written by a client can convert to nan or inf.
    if (!std::isfinite(focal) || focal <= 0.0)
    {
        logError("The focal length must be strictly positive: %1", {QString::number(focal)});
        finish(OST::Error, "error", "invalidfocal", "The focal length is not strictly positive", 0.0);
        return;
    }

    finish(OST::Ok, "ready", "computed", "Maximum exposure computed", 500.0 / focal);
}

// The result is written before the state: a client that sees "ready" can read it at once.
// A numeric element always has a value, so 0 stands for "no result".
void Maxexposure::finish(OST::State state, const QString &statedescription, const QString &event,
                         const QString &eventdescription, double exposure)
{
    getEltFloat("result", "maxexposure")->setValue(exposure, true);
    getProperty("result")->setState(state, true);

    // Through setElt, so that the rule of the property holds.
    getProperty("actions")->setElt("compute", false, true);
    getProperty("actions")->setState(state, true);

    setStateEvent(state, statedescription, event, eventdescription);
}
