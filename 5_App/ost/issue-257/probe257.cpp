// A module library of the proof of OST #257, never part of OST: what a module loaded for real
// receives from the controller as its availableModuleLibs (Controller::loadModule(), the
// controller's _availableModuleLibs), written with the type of every value, so that two
// ostservers can be compared on it (prove257.py, criterion 4 of 5_App/ost/issue-257/README.md).
//
// The controller calls initialize() twice: when it reads the library's description
// (checkModules(), an empty map) and when a configuration loads the module (the map). Only the
// second writes, to the file named by OST257_PROBE_OUT. The module itself is a bare Basemodule.

#include <QtCore>
#include "basemodule.h"

static QJsonValue typed(const QVariant &v)
{
    QJsonObject o;
    o["type"] = QString::fromLatin1(v.typeName());
    switch (v.typeId())
    {
        case QMetaType::QVariantMap:
        {
            QJsonObject m;
            const QVariantMap map = v.toMap();
            for (auto it = map.constBegin(); it != map.constEnd(); ++it)
            {
                m[it.key()] = typed(it.value());
            }
            o["value"] = m;
            break;
        }
        case QMetaType::QVariantList:
        case QMetaType::QStringList:
        {
            QJsonArray a;
            for (const QVariant &e : v.toList())
            {
                a.append(typed(e));
            }
            o["value"] = a;
            break;
        }
        case QMetaType::QDateTime:
            o["value"] = v.toDateTime().toString(Qt::ISODateWithMs);
            break;
        default:
            o["value"] = v.toString();
    }
    return o;
}

extern "C" __attribute__((visibility("default"))) Basemodule *initialize(QString name, QString label,
        QString profile, QVariantMap availableModuleLibs)
{
    const QString out = qEnvironmentVariable("OST257_PROBE_OUT");
    if (!availableModuleLibs.isEmpty() && !out.isEmpty())
    {
        QFile file(out);
        if (file.open(QIODevice::WriteOnly | QIODevice::Truncate))
        {
            file.write(QJsonDocument(typed(QVariant(availableModuleLibs)).toObject()).toJson());
        }
    }
    return new Basemodule(name, label, profile, availableModuleLibs);
}
