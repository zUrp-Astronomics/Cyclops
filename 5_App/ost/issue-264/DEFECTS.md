# What was found wrong in OST

**Date** : 2026-11-08
**Dernière révision** : 2026-11-09
**Statut** : active — listed, not corrected: the base (`libs/`), another module and the front are out of this patch
**Référencé par** : `5_App/ost/issue-264/README.md`

Each entry is observed in CI run 4582 unless it says otherwise; the identifiers are those of
`proof-output.txt`. Lines are at `05aa1ef0`.

| # | Defect | Proof | Where |
|---|---|---|---|
| 1 | **`autoupdate` on an element is inert** while the property has the default. An element declaring `"autoupdate": false` is written by the base all the same; only the property's own `"autoupdate": false` opts out. `navigator.cpp:84` says the opposite. `dummy` shows it as it is. | `autoupdate.element-flag-inert` | `libs/basemodule.cpp:234`, `libs/model/property/propertybase.h:456` |
| 2 | **A module deriving from `Basemodule` alone never reaches `onExternalEvent`**: `Basemodule::onExternalEventIndi` returns `false` and the root stops on it. | `Q1.basemodule-alone`, `Q1.control-indimodule` | `libs/basemodule.cpp:317`, `:86` |
| 3 | **A miss of `getProperty` leaves a null entry in the store, and the next full dump kills the server** (SIGSEGV). A wrong key is a crash on the next client that asks for a dump. | `Q7.getproperty-miss-store`, `Q7.dump-after-a-miss-exit` | `libs/datastore.cpp:32` |
| 4 | **`setStateEvent` on a module with no `signals` kills the server** (SIGSEGV). | `Q7.setstateevent-without-signals` | `libs/basemodule.cpp:845`, `libs/datastore.cpp:32` |
| 5 | **The front's group choice loses the selection under `AtMostOne`.** The `SA` it sends (chosen true, the others false) is applied in key order, and `setElt` under `AtMostOne` clears the siblings for any value, so a later `false` clears the chosen one: all three end false. Rule 0 and rule 2 are not affected. | `Q8.rule1-atmostone` | `libs/model/property/propertymulti.cpp:194`, `:315`, `front/js/render.js:789` |
| 6 | **A client's grant is removed when any connection from its address closes.** Grants are kept by peer address and removed at each disconnect: a second tab or client on the same machine that closes leaves the first refused (`Client not granted for updates`) until a new connection is made. | `note.grant-lost-on-disconnect` | `src/wshandler.cpp:309`, `:142` |
| 7 | **An `otherModule*` call with an empty name reaches `GlobalDatastore`**, whose object name is empty, and logs `invalid event data content`. The survey read "problem finding module". The caller is told nothing. | `Q9.empty-slave-name` | `src/controller.cpp:1664`, `:1668` |
| 8 | **`prgtype: progressbar` is not a value the factory reads**: the element stays a spinner. `sequencer.json:146` declares it. | `Q16.prgtype-progressbar` | `libs/utils/elementfactory.cpp:204`, `libs/model/element/elementprg.h:185` |
| 9 | **A batch ending on an unchanged element is not published**: the earlier writes stay invisible to clients until a later event on the property. Modules batch this way (`src/modules/focus/focus.cpp:255`). | `Q17.unpublished-batch` | `libs/model/element/elementtemplate.h:546` |
| 10 | **`startup.indiatstart` and `devatstart` set to false do not hold**: the 2-second timer connects the server regardless and every connect then connects every device. | `Q6.startup-flags` | `libs/indimodule.cpp:43`, `:243`, `:979` |
| 11 | **`meteo` and `indipanel` connect to INDI in their constructors**, so also when the server only inspects their libraries. | `Q5.library-inspection` (the connections); the attribution is from reading | `src/modules/meteo/meteo.cpp:25`, `src/modules/indipanel/indipanel.cpp:42` |
| 12 | **`allsky`'s `gps.add` can never fire**: `SV` is refused (no `directedit`) and the form's `SA` does not reach a handler that tests `SV` only. Played on the equivalent probe property, not on `allsky` itself. | `Q8.rule2-any`; `src/modules/allsky/allsky.cpp:132` | `src/modules/allsky/allsky.json:296` |
| 13 | **`:Dummy.fr.md` does not resolve against a lowercase resource name**, and `getHelpContent` has no caller: `.qrc` help files are unreachable. | `Q13.help-resource` | `libs/basemodule.cpp:415`, `:413` |
| 14 | **`dev-client` gives `rule` a default of `0`**: the factory's default is `Any` (2). `dev-module` says what the code does; `dev-client` is not corrected. | read | `documentation/content/dev/dev-client/structure.en.md:115`, `libs/utils/propertyfactory.cpp:109` |
| 15 | **`dev-client` calls `autoupdate` internal**: it decides whether a click applies. Same treatment. | read | `documentation/content/dev/dev-client/structure.en.md:199`, `libs/basemodule.cpp:234` |
| 16 | **`dev-client` says `ee` is sent on the backend's initiative**: the property turns each element `ee` into `ea`, and nothing sends `ee` in the run. Same treatment. | `Q17.anything-sends-ee` | `documentation/content/dev/dev-client/server-messages.en.md:263`, `libs/model/property/propertymulti.cpp:614` |
| 17 | **The comment of `setMin`/`setMax` says bounds validation is not enabled by it; the code sets `mUseMinMax`.** The bounds are enforced as soon as `min` or `max` is declared. | read | `libs/model/element/elementtemplate.h:283`, `:290` |
| 18 | **A numeric element without `min` and `max` is dumped with both at `0`, and the web interface's number field copies them onto its input**, which bounds its arrows to 0 (a typed value still passes). Besides, `max()` returns `int` even on a float element, so a dumped `max` loses its decimals. | read, not run | `libs/utils/elementjsondumper.cpp:116`, `front/js/render.js:357`, `libs/model/element/elementtemplate.h:299` |
| 19 | **`documentation/content/dev/dev-server/` has no `_index.en.md`**, only the four translations. | read | `documentation/content/dev/dev-server/` |

## Section 8 of the survey

Confirmed by the run: 1 (above, 1), 2 (above, 2), 8 (above, 3, which is worse than the survey wrote), 13 (above, 13), 23 (above, 9).

Solved by the rewrite, not by a change of the base: 19 (`dummy.json`'s dead keys and typos), 20 (`dummy`'s empty `newDevice`).

Not run, because the run does not reach them: 3 (`allsky`'s values), 4 (`meteo`'s grids), 5 (`freevalue`), 6 and 7 (keys a JSON element does not read), 9 and 10 (getters on missing elements), 11 (comment), 12 (`gd` line number), 14 to 18, 21, 22.
