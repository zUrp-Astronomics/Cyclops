#ifndef MAXEXPOSURE_MODULE_h_
#define MAXEXPOSURE_MODULE_h_
#include <indimodule.h>

#if defined(MAXEXPOSURE_MODULE)
#  define MODULE_INIT Q_DECL_EXPORT
#else
#  define MODULE_INIT Q_DECL_IMPORT
#endif

/*!
 * Longest exposure, in seconds, before the stars trail, by the rule of 500:
 * 500 divided by the focal length in millimetres.
 * Drives no device: it derives from IndiModule because only that class hands client writes
 * over to onExternalEvent().
 */
class MODULE_INIT Maxexposure : public IndiModule
{
        Q_OBJECT

    public:
        Maxexposure(QString name, QString label, QString profile, QVariantMap availableModuleLibs);
        ~Maxexposure();

    protected:
        void onExternalEvent(OST::ExtEvent event) override;

    private:
        void compute();
        void finish(OST::State state, const QString &statedescription, const QString &event,
                    const QString &eventdescription, double exposure);
};

extern "C" MODULE_INIT Maxexposure *initialize(QString name, QString label, QString profile,
        QVariantMap availableModuleLibs);

#endif
