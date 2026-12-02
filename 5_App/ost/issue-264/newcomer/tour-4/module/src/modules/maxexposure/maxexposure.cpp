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

    // This module has no role, so it has to ask for "signals" itself.
    giveMeAState();
}

Maxexposure::~Maxexposure()
{
}

// The base has already applied the value: the button is lit when the client pressed it.
void Maxexposure::onExternalEvent(OST::ExtEvent event)
{
    const bool isWrite = event.ev == OST::ExtEvType::SV || event.ev == OST::ExtEvType::SA;
    if (isWrite && event.prpkey == "actions" && getBool("actions", "compute"))
    {
        compute();
    }
}

void Maxexposure::compute()
{
    const double focal = getFloat("telescope", "focallength");
    const bool valid = focal > 0.0;
    const OST::State state = valid ? OST::Ok : OST::Error;
    const double exposure = valid ? 500.0 / focal : 0.0;

    // A numeric element cannot be empty: 0 means "no result", and 500/focal is never 0.
    getEltFloat("result", "maxexposure")->setValue(exposure, true);
    getProperty("actions")->setElt("compute", false, true);
    getProperty("actions")->setState(state, true);

    // Last, so that a client told the state can already read the result.
    if (valid)
    {
        setStateEvent(OST::Ok, "ready", "computed", "Longest exposure computed", exposure);
    }
    else
    {
        logWarning("The focal length must be strictly positive, got %1", {focal});
        setStateEvent(OST::Error, "error", "invalidfocal", "The focal length must be strictly positive");
    }
}
