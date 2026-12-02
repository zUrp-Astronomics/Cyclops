#ifndef MAXEXPOSURE_MODULE_h_
#define MAXEXPOSURE_MODULE_h_
#include <indimodule.h>

#if defined(MAXEXPOSURE_MODULE)
#  define MODULE_INIT Q_DECL_EXPORT
#else
#  define MODULE_INIT Q_DECL_IMPORT
#endif

/*!
 * Computes the longest exposure before the stars start to trail, by the rule of 500:
 * 500 divided by the focal length in millimetres. It drives no device.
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
};

extern "C" MODULE_INIT Maxexposure *initialize(QString name, QString label, QString profile, QVariantMap availableModuleLibs);

#endif
