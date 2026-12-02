// A module library of the bench that cannot be described, for the part `probe` of ost_bench.py (the lot
// L5, L5.4): its `initialize`, which ostserver's probe calls to create the library's module, crashes
// (OST_BENCH_CRASH, libostbenchcrash.so) or never returns (OST_BENCH_HANG, libostbenchhang.so). Built by
// tests/run.sh, installed by the part beside ostserver only; in no patch of the series, in no package.
#include <QString>
#include <QVariantMap>
#include <unistd.h>

class Basemodule;

extern "C" Basemodule *initialize(QString name, QString label, QString profile, QVariantMap availableModuleLibs)
{
    Q_UNUSED(name);
    Q_UNUSED(label);
    Q_UNUSED(profile);
    Q_UNUSED(availableModuleLibs);
#if defined(OST_BENCH_CRASH)
    // A module whose constructor writes where nothing is: SIGSEGV.
    volatile int *nowhere = nullptr;
    *nowhere = 1;
#elif defined(OST_BENCH_HANG)
    // A module whose constructor waits for what never comes.
    for (;;) pause();
#else
#error "OST_BENCH_CRASH or OST_BENCH_HANG"
#endif
    return nullptr;
}
