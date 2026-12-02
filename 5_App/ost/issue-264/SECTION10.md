# Answers to section 10 of the survey

**Date** : 2026-11-08
**Dernière révision** : 2026-11-08
**Statut** : active — the points the survey read but did not run, with what CI run 4582 observed
**Référencé par** : `5_App/ost/issue-264/README.md`

Each answer cites its line of `proof-output.txt` (`[answer] Q<n>…`). **A result that contradicts the
survey is marked as such.**

| Point | Answer |
|---|---|
| 1 | **Confirmed.** A module deriving from `Basemodule` alone: the base applies the `SV`, its `onExternalEvent` is not reached (`Q1.basemodule-alone`, 0 times); the same `SV` on an `IndiModule` reaches it (`Q1.control-indimodule`, 1 time). |
| 2 | **Confirmed.** The base applies an `SV` on a `directedit` button before the handler, which reads it as true (`Q2.base-applies-before-handler`); a redundant `setValue(true, true)` in the handler then emits nothing: one `ea` for the `SV` (`Q2.settrue-emits-nothing`). |
| 3 | **Confirmed.** The module's `.qrc` loads with no `Q_INIT_RESOURCE` (`Q3`, and `check264.py` for the absence in the code). |
| 4 | Not run: a macro mismatch between header and CMake concerns the modules that have one, not `dummy`, whose macro now matches. |
| 5 | With no module configured, ostserver opens connections to the INDI port while it only inspects its libraries, from `meteo` and `indipanel`, which connect in their constructors (`Q5`: 3 connections in run 4582, 2 in run 4576, against a server that closes at once). It ends with 12 threads; `stacker`'s four are joined by its destructor. Attribution of the connections to these two modules is from reading their constructors: `src/modules/meteo/meteo.cpp:25`, `src/modules/indipanel/indipanel.cpp:42`. |
| 6 | **Confirmed: neither flag holds.** With `indiatstart`, `devatstart` and `confsatstart` saved `false` in a profile, the module connects to the INDI server anyway and the camera is connected within seconds (`Q6`), through the 2-second timer (`libs/indimodule.cpp:43,243`) and the connect after any `connectIndi` (`libs/indimodule.cpp:979`). |
| 7 | **Confirmed, and worse for the store.** `setStateEvent` on a module with no `signals` kills the server, exit -11 (`Q7.setstateevent-without-signals`). A miss of `getProperty` leaves the key in the store (`Q7.getproperty-miss-store`), and **the next full dump (`DU`) crashes the server**, exit -11 (`Q7.dump-after-a-miss-exit`), a consequence the survey did not state. |
| 8 | Reading `front/js/render.js` (`:694`, `:715`, `:789`): a `directedit` bool is sent by `SV`; a bool without `directedit` under rule 0 or 1 is a group, sent at once by `SA` with the chosen one true, the others false; under rule 2 it goes to the property's form, by `SA` on save. Played on a probe (`Q8`): `SV` on a bool without `directedit` is refused in every rule; that `SA` is applied under rules 0 and 2, and **under rule 1 it loses the choice: all three false** (see `DEFECTS.md`). `allsky`'s `gps.add` (rule 2, no `directedit`) therefore goes to the form and its handler tests `SV` only (`src/modules/allsky/allsky.cpp:132`): it can never fire, as read. |
| 9 | **Contradicts the survey.** The survey read that an empty name matches every module, so "problem finding module" fires. Observed: nothing of the kind; the request reaches `GlobalDatastore`, whose object name is empty, and it logs `invalid event data content` (`Q9`). The caller still learns nothing. |
| 10 | Not run: `meteo`'s `selection`, not `dummy`. |
| 11 | Not run: `allsky`'s delay edit, not `dummy`. |
| 12 | For `dummy`'s callbacks: `onAfterInit`, `onExternalEvent`, `onOtherModuleEvent` and a `QTimer` on the module's thread; `onUpdateProperty` on another thread (`Q12`, `threads.reported`). Element writes from that callback cross threads: `onUpdateProperty` writes `indistatus` there. |
| 13 | `:Dummy.fr.md` does not resolve against the lowercase `dummy.fr.md` of the original `.qrc`; the lowercase name does (`Q13`, played on the original build). The rewritten module drops that file: nothing reads it (`getHelpContent` has no caller). |
| 14 | Not run: `planner`'s `data.toMap()`, not `dummy`. |
| 15 | Not run: `blindpec`'s stretch, not `dummy`. |
| 16 | A local list of values works on an `int` and on a `float` element (`lov.int-and-float-locals`). `prgtype: progressbar` is not a value the factory tests: the element keeps its default, and a client reads `spinner` (`Q16`). So `sequencer`'s `progressbar` renders as a spinner. |
| 17 | **Confirmed.** A batch ending on an unchanged element is not published: no event carries the new value of the first element, and a fresh dump does (`Q17.unpublished-batch`). Nothing sends `ee` in this run: 0 among 192 messages (`Q17.anything-sends-ee`). |
