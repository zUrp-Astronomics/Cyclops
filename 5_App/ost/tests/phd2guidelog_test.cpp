// Two PHD2 guide logs opened in the same second, under the same base name - the guider's and
// BlindPEC's (src/modules/guider/guider.cpp, src/modules/blindpec/blindpec.cpp: "PHD2_GuideLog") -
// then a row each: each must have a file of its own, with its own header and its row. Built against
// OST's libs/phd2guidelog.h and libostbasemodule by run.sh; exit 0 when it holds, 1 when it does not.
#include <phd2guidelog.h>

#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QThread>
#include <cstdio>

static QString contents(const QString &path)
{
    QFile f(path);
    return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()) : QString();
}

int main()
{
    QTemporaryDir dir;
    if (!dir.isValid())
        return 2;
    // Both opened early in one second, so that their times, to the second, are the same.
    while (QDateTime::currentDateTime().time().msec() > 300)
        QThread::msleep(20);
    PHD2GuideLog guider, blindpec;
    PHD2GuideLog::HeaderInfo h;
    h.equipmentProfile = "Guider";
    guider.open(dir.path(), "PHD2_GuideLog", h);
    h.equipmentProfile = "BlindPEC";
    blindpec.open(dir.path(), "PHD2_GuideLog", h);
    PHD2GuideLog::Row r;
    r.dx = 1.25;
    guider.writeRow(r);
    r.dx = 2.5;
    blindpec.writeRow(r);
    const QString a = guider.fileName(), b = blindpec.fileName();
    guider.close();
    blindpec.close();

    const QStringList files = QDir(dir.path()).entryList(QDir::Files, QDir::Name);
    const QString ca = contents(a), cb = contents(b);
    std::printf("phd2guidelog: the guider's log %s, BlindPEC's %s; the files: %s\n",
                qPrintable(QFileInfo(a).fileName()), qPrintable(QFileInfo(b).fileName()), qPrintable(files.join(", ")));
    bool ok = true;
    auto check = [&ok](bool holds, const char *what)
    {
        std::printf("phd2guidelog: %s: %s\n", what, holds ? "yes" : "NO");
        ok = ok && holds;
    };
    check(a != b && files.size() == 2, "two files");
    check(ca.contains("Equipment Profile = Guider") && !ca.contains("BlindPEC"), "the guider's file has its header only");
    check(cb.contains("Equipment Profile = BlindPEC") && !cb.contains("= Guider"), "BlindPEC's file has its header only");
    check(ca.contains(",1.250,") && !ca.contains(",2.500,"), "the guider's file has its row only");
    check(cb.contains(",2.500,") && !cb.contains(",1.250,"), "BlindPEC's file has its row only");
    std::printf("phd2guidelog: %s\n", ok ? "passed" : "FAILED");
    return ok ? 0 : 1;
}
