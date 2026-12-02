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
    setMetadata("description", "Longest exposure before stars trail (rule of 500)");
    setMetadata("thisversion", QString::fromStdString(Version::GIT_TAG));

    // No role is taken here, so "signals" has to be asked for explicitly.
    giveMeAState();

    giveMeAnActions();
    OST::PropertyMulti *actions = getProperty("actions");
    actions->setRule(OST::SwitchsRule::AtMostOne);
    OST::ElementBool *button = new OST::ElementBool("compute", "Compute", "10", "");
    button->setValue(false, false);
    button->setDirectEdit(true);
    actions->addElt(button);
}

Maxexposure::~Maxexposure()
{
}

void Maxexposure::onExternalEvent(OST::ExtEvent event)
{
    if ((event.ev != OST::ExtEvType::SV && event.ev != OST::ExtEvType::SA) || event.prpkey != "actions")
    {
        return;
    }
    // The base has already applied the value: reading it back tells a press from a write of false.
    if (getBool("actions", "compute"))
    {
        compute();
    }
}

void Maxexposure::compute()
{
    const double focal = getFloat("telescope", "focallength");

    // The element deliberately has no "min": the base would then refuse a value of 0 or less and
    // keep the previous focal length, and this error could never be reported.
    // Written as a negation so NaN is refused too: a client can send the string "nan".
    if (!(focal > 0.0))
    {
        // 0 stands for "no result": a valid result is always above 0.
        getEltFloat("result", "maxexposure")->setValue(0.0, true);
        releaseCompute(OST::Error);
        logError("Focal length must be strictly positive, got %1", {focal});
        setStateEvent(OST::Error, "error", "invalidfocal", "Focal length must be strictly positive", focal);
        return;
    }

    const double seconds = 500.0 / focal;
    getEltFloat("result", "maxexposure")->setValue(seconds, true);
    releaseCompute(OST::Ok);
    setStateEvent(OST::Ok, "ready", "computed", "Maximum exposure computed", seconds);
}

// Goes through setElt so the rule of the property holds.
void Maxexposure::releaseCompute(OST::State state)
{
    getProperty("actions")->setElt("compute", false, true);
    getProperty("actions")->setState(state, true);
}
