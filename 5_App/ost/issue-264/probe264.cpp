// A module library of the proof of OST #264, never part of OST: what only a deliberately wrong
// module can show (5_App/ost/issue-264/README.md). Built twice from this file by prove.sh:
//   libostprobe264.so       class Probe264, a bare Basemodule (the case the catalogue does not hold);
//   libostprobe264indi.so   class Probe264indi, an IndiModule, the control and the pitfalls.
// Its properties come from the file named by OST264_PROBE_JSON (probe264.json). Each thing it does
// is appended as a JSON line to the file named by OST264_PROBE_OUT.

#include <QtCore>
#include <QJsonDocument>
#include "indimodule.h"

#if defined(PROBE_INDI)
#  define PROBE_BASE IndiModule
#  define PROBE_CLASS Probe264indi
#  define PROBE_NAME "Probe264indi"
#else
#  define PROBE_BASE Basemodule
#  define PROBE_CLASS Probe264
#  define PROBE_NAME "Probe264"
#endif

class PROBE_CLASS : public PROBE_BASE
{
    public:
        PROBE_CLASS(QString name, QString label, QString profile, QVariantMap availableModuleLibs)
            : PROBE_BASE(name, label, profile, availableModuleLibs)
        {
            loadOstPropertiesFromFile(qEnvironmentVariable("OST264_PROBE_JSON"));
        }
        void onAfterInit(void) override
        {
            PROBE_BASE::onAfterInit();
            if (qEnvironmentVariable("OST264_PROBE_ACTION") == "state")
            {
                // There is no "signals" property on this bare module.
                setStateEvent(OST::Busy, "busy", "probe", "setStateEvent without signals");
            }
        }

    protected:
        void onExternalEvent(OST::ExtEvent event) override
        {
            QVariantMap record;
            record["module"] = getModuleName();
            record["hook"] = "onExternalEvent";
            record["event"] = OST::ExtEvToString(event.ev);
            record["property"] = event.prpkey;
            record["element"] = event.eltkey;
            if (event.prpkey == "probe" && event.eltkey == "btn")
            {
                // Point 2 of the survey: the base has already written the button; a redundant
                // setValue(true, true) then publishes nothing.
                record["seen"] = getBool("probe", "btn");
                getEltBool("probe", "btn")->setValue(true, true);
            }
            write(record);
            if (event.prpkey == "probe" && event.eltkey == "batch")
            {
                // A batch whose last write changes nothing is not published.
                getEltString("probe", "batcha")->setValue("batch applied", false);
                getEltInt("probe", "value")->setValue(getInt("probe", "value"), true);
            }
            if (event.prpkey == "probe" && event.eltkey == "storemiss")
            {
                QVariantMap r;
                r["hook"] = "storemiss";
                r["before"] = getStore().contains("absentkey");
                OST::PropertyMulti *p = getProperty("absentkey");
                r["returned_null"] = p == nullptr;
                r["after"] = getStore().contains("absentkey");
                write(r);
            }
            if (event.prpkey == "probe" && event.eltkey == "emptyslave")
            {
                otherModuleSetValue("", "probe", "value", 1);
            }
            if (event.prpkey == "probe" && event.eltkey == "help")
            {
                QVariantMap r;
                r["hook"] = "help";
                r["exists_capitalised"] = QFile::exists(":Dummy.fr.md");
                r["exists_lowercase"] = QFile::exists(":dummy.fr.md");
                write(r);
            }
        }

    private:
        void write(const QVariantMap &record)
        {
            QFile file(qEnvironmentVariable("OST264_PROBE_OUT"));
            if (file.open(QIODevice::WriteOnly | QIODevice::Append))
            {
                file.write(QJsonDocument(QJsonObject::fromVariantMap(record)).toJson(QJsonDocument::Compact) + "\n");
            }
        }
};

extern "C" Q_DECL_EXPORT PROBE_CLASS *initialize(QString name, QString label, QString profile, QVariantMap availableModuleLibs)
{
    return new PROBE_CLASS(name, label, profile, availableModuleLibs);
}

