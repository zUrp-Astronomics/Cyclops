// Module libraries of the bench that make two mistakes an author makes, for the part `missing` of ost_bench.py
// (O-074 and O-075, the lot L5, L5.15). Built by tests/run.sh against libostbasemodule, installed by the part beside
// ostserver only; in no patch of the series, in no package.
//   libostbenchmiss.so (OST_BENCH_MISS): a module with its state (giveMeAState(), declareReportsItsState(): it may
//     rest), whose order `orders.miss` asks its store for a property it does not hold (getProperty()), and writes in
//     `seen` what it was given (`returnednull`) and whether its store holds the key after it (`kept`);
//   libostbenchnostate.so (OST_BENCH_NO_STATE): a module that declared no state (no giveMeAState(), no
//     defineMeAs*()), whose order `orders.state` calls setStateEvent();
//   libostbenchctorstate.so (OST_BENCH_NO_STATE_CONSTRUCTOR): the same module, which also calls setStateEvent() in
//     its constructor, where its probe runs it.
// Each order, once done, counts itself in `seen.calls`: the event of that count is what tells the client that the
// worker took the order. No Q_OBJECT (built without moc): to Qt its class is Basemodule, and its description says so.
#include <basemodule.h>

#if !defined(OST_BENCH_MISS) && !defined(OST_BENCH_NO_STATE) && !defined(OST_BENCH_NO_STATE_CONSTRUCTOR)
#error "OST_BENCH_MISS, OST_BENCH_NO_STATE or OST_BENCH_NO_STATE_CONSTRUCTOR"
#endif

namespace
{
// The key the module asks for and never created.
const QString MISSING_KEY = QStringLiteral("nosuchproperty");
}

class BenchMistakes : public Basemodule
{
    public:
        BenchMistakes(QString name, QString label, QString profile, QVariantMap availableModuleLibs)
            : Basemodule(name, label, profile, availableModuleLibs)
        {
            setMetadata("description", "A module of OST's bench that makes an author's mistakes");
#if defined(OST_BENCH_MISS)
            giveMeAState();
            declareReportsItsState();
#endif
            auto *orders = new OST::PropertyMulti("orders", "Orders", OST::ReadWrite, "Orders", "", "10", false, false);
            for (const QString &key : {QStringLiteral("miss"), QStringLiteral("state")})
            {
                auto *order = new OST::ElementBool(key, key, "10", "");
                order->setDirectEdit(true);
                order->setAutoUpdate(true);
                orders->addElt(order);
            }
            createProperty(orders);
            auto *seen = new OST::PropertyMulti("seen", "What the orders saw", OST::ReadOnly, "Orders", "", "20", false,
                                                false);
            seen->addElt(new OST::ElementInt("calls", "Orders done", "10", ""));
            seen->addElt(new OST::ElementBool("returnednull", "getProperty() gave nullptr", "20", ""));
            seen->addElt(new OST::ElementBool("kept", "The store holds the key after it", "30", ""));
            createProperty(seen);
#if defined(OST_BENCH_NO_STATE_CONSTRUCTOR)
            setStateEvent(OST::Idle, "in its constructor", "", "");
#endif
        }

    protected:
        void onExternalEvent(OST::ExtEvent event) override
        {
            if (event.ev != OST::ExtEvType::SV || event.prpkey != "orders") return;
            if (event.eltkey == "miss")
            {
                OST::PropertyMulti *missing = getProperty(MISSING_KEY);
                // Each sent when it changes, before the count: an element's event carries that element alone.
                getEltBool("seen", "returnednull")->setValue(missing == nullptr, true);
                getEltBool("seen", "kept")->setValue(getStore().contains(MISSING_KEY), true);
            }
            else if (event.eltkey == "state")
            {
                setStateEvent(OST::Busy, "asked by the bench", "", "");
            }
            else
            {
                return;
            }
            getEltBool("orders", event.eltkey)->setValue(false, false);
            OST::ElementInt *calls = getEltInt("seen", "calls");
            calls->setValue(calls->value() + 1, true);
        }
};

extern "C" Q_DECL_EXPORT Basemodule *initialize(QString name, QString label, QString profile,
        QVariantMap availableModuleLibs)
{
    return new BenchMistakes(name, label, profile, availableModuleLibs);
}
