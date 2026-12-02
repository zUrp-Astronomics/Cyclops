#include "maxexposure.h"
#include "version.cc"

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
    setMetadata("description", "Longest exposure before star trailing, by the rule of 500");
    setMetadata("thisversion", QString::fromStdString(Version::GIT_TAG));

    // This module has no role, so it must ask for "signals" itself.
    giveMeAState();
}

Maxexposure::~Maxexposure()
{
}

// The base has already applied the value: the button reads true on a press, for SV and SA alike,
// and false when a client merely sets it back.
void Maxexposure::onExternalEvent(OST::ExtEvent event)
{
    if ((event.ev == OST::ExtEvType::SV || event.ev == OST::ExtEvType::SA)
            && event.prpkey == "actions" && getBool("actions", "compute"))
    {
        compute();
    }
}

void Maxexposure::compute()
{
    const double focal = getFloat("parms", "focallength");

    // The state goes out last: a client that sees it can rely on the result being up to date.
    if (!(focal > 0.0))
    {
        // A numeric element always holds a value: 0 is what "no result" is published as.
        getEltFloat("result", "maxexposure")->setValue(0.0, true);
        releaseCompute(OST::Error);
        logWarning("Focal length must be strictly positive, got %1", {focal});
        setStateEvent(OST::Error, "error", "invalidfocal", "focal length is not strictly positive");
        return;
    }

    const double seconds = 500.0 / focal;
    getEltFloat("result", "maxexposure")->setValue(seconds, true);
    releaseCompute(OST::Ok);
    setStateEvent(OST::Ok, "ready", "computed", "maximum exposure computed", seconds);
}

// Goes through setElt so that the rule of the property holds.
void Maxexposure::releaseCompute(OST::State state)
{
    getProperty("actions")->setElt("compute", false, true);
    getProperty("actions")->setState(state, true);
}
