# Concept table of the rewritten `dummy`

**Date** : 2026-11-08
**Dernière révision** : 2026-11-08
**Statut** : active — the table the module documentation is written from; checked by `check264.py`
**Référencé par** : `5_App/ost/issue-264/README.md`

Each concept names the properties (`property` or `property.element`) of `src/modules/dummy/dummy.json`
or of what the code creates, and the C++ functions of `dummy.cpp`. `check264.py` parses this table and
checks that every key and every function exists.

| Concept | Properties | Functions |
|---|---|---|
| Element types | `types.flag`, `types.count`, `types.ratio`, `types.text`, `types.day`, `types.hour`, `types.moment`, `types.lamp`, `types.meter`, `types.picture`, `types.clip` | `Dummy::refreshTypes` |
| permission | `permro`, `permwo`, `permrw` | `Dummy::onSetValue` |
| directedit | `direct.alone`, `direct.first`, `direct.second`, `directresult` | `Dummy::onSetValue`, `Dummy::onSetAll` |
| autoupdate | `autodefault`, `autooff.even`, `autooff.forced` | `Dummy::onAutoOffValue` |
| Bool group rules | `ruleone`, `ruleatmost`, `ruleany`, `ruleactions.next`, `ruleresult` | `Dummy::refreshRuleResult`, `Dummy::releaseButton` |
| LOV scopes | `lovs.local`, `lovs.localint`, `lovs.localfloat`, `lovs.module`, `lovs.controller`, `lovactions.add`, `lovactions.remove` | `Dummy::changeLovs` |
| Grids | `gridedit`, `gridsum`, `gridlog` | `Dummy::onGridEvent`, `Dummy::refreshGridSum` |
| Profiles | `profiled`, `unprofiled`, `profileinfo` | `Dummy::onOwnEvent` |
| Graphs | `graphxy`, `graphdy`, `graphphd`, `graphsxy`, `graphsdy`, `graphactions` | `Dummy::feedGraphs`, `Dummy::clearGraphs` |
| Inter-module communication | `slaves.peermodule`, `peerparms`, `peeractions`, `peerinbox`, `peerlines`, `peerresult` | `Dummy::onPeerButton`, `Dummy::onPeerEvent`, `Dummy::onOtherModuleEvent`, `Dummy::onModuleQuery` |
| INDI specifics | `devices`, `parms`, `indiparms`, `indiactions.readmount`, `indiactions.settemp`, `indiactions.toggleframe`, `indistatus`, `threadinfo` | `Dummy::readMount`, `Dummy::setCcdTemperature`, `Dummy::toggleFrameType`, `Dummy::onUpdateProperty` |
| i18n logs | `logactions.debug`, `logactions.info`, `logactions.warning`, `logactions.error` | `Dummy::logLine` |
| Module skeleton | | `initialize`, `Dummy::Dummy` |
| Status and signals | `signals`, `job.runs` | `Dummy::startJob`, `Dummy::endJob` |
| Device and slave guards | `slaves.peermodule`, `guardparms.watchdog`, `indiactions.shoot`, `devices.camera` | `Dummy::requireDevice`, `Dummy::peerName`, `Dummy::onWatchdog`, `Dummy::startCapture` |
| Action buttons | `actions.start`, `actions.abort`, `jobparms` | `Dummy::startJob`, `Dummy::abortJob`, `Dummy::endJob`, `Dummy::releaseActions`, `Dummy::releaseButton` |
| Images and previews | `image.image`, `imgparms.stretch`, `indiactions.shoot`, `indistatus.previews` | `Dummy::startCapture`, `Dummy::onUpdateProperty`, `Dummy::onNewImage`, `Dummy::refreshPreview` |
| Life cycle | `lifeparm`, `lifeinfo` | `Dummy::Dummy`, `Dummy::onAfterInit`, `Dummy::~Dummy` |
| Dynamic properties | `dynactions.create`, `dynactions.delete`, `dynactions.send` | `Dummy::changeDynamicProperty` |
| Enable and disable | `lockable`, `lockactions.lock`, `lockactions.unlock`, `jobparms` | `Dummy::onSetValue`, `Dummy::startJob` |
| Progress | `job.bar`, `job.spinner`, `types.meter` | `Dummy::onJobTick`, `Dummy::endJob` |
| Icon clicks | `icons`, `iconresult` | `Dummy::onIconEvent` |
| Families | `slaves.familymember` | `Dummy::Dummy` |
