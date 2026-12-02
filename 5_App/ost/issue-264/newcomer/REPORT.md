# The newcomer test of the dev-module documentation (OST #264, phase 4)

**Date** : 2026-11-09
**Dernière révision** : 2026-11-09
**Statut** : active — four tours played, every confusion answered below; the last tour reported two small gaps that were corrected after it, so no tour was played on the final text (limit of the protocol: four tours)
**Référencé par** : `5_App/ost/issue-264/README.md`

OST's issue 264 ends with this test: a fresh agent, given the repository and the documentation and nothing else, builds a new trivial module end to end, and every point of confusion is a gap to fix. This page records the four tours, each confusion in the agent's own words, and what was done with it.

## How a tour is played

- **A fresh agent, each time.** `run-tour.sh` starts `claude -p` (Claude Opus, the model of this work) in a `bwrap` jail: its own home, the OST tree read-write at `/home/dev/ost`, `/usr` and the system's certificates, nothing else. No project instruction, no MCP, no sub-agents, no web tools. The statement of the tour is its only message; it is versioned word for word as `tour-N/prompt.txt` (`statement.en.txt`, `statement.fr.txt`), and the two statements are the same in their two languages.
- **The tree.** OST at `05aa1ef0` with the `0001` and the `0002` as they stood at that tour, by `git am`, exported (`git archive`) for tours 1 to 3 and a real checkout, with its history, for tour 4. `tour-N/patches.txt` holds the fingerprints of the two patches that tour read.
- **The statement** says what the module does: a focal length written by a client, an action `compute` that gives the longest exposure by the rule of 500, a published result, a published state (ready, or error if the focal length is not strictly positive). It cites no page, and asks for a closing report of everything confusing. It is not `dummy`: no INDI device, no timer, no catalogue.
- **What was read.** `tour-N/reads.txt` is extracted from the trace by `reads.py`: every `Read`, `Grep`, `Glob`, the files named in the Bash commands, and the Bash commands verbatim. `tour-N/trace.jsonl` is the trace reduced to the agent's own messages and tool calls (no tool results, no thinking), so `reads.py` can be replayed on it: `python3 -I reads.py --tree <copy of the tree> tour-N/trace.jsonl`, with the copy made from `patches.txt`'s patches. In all four tours the section "outside the tree" of `reads.txt` is empty, and the jail would not have shown it otherwise. The limit: the list of files named in Bash commands is a best effort (globs and names built by the shell are not resolved), the commands themselves are all there.
- **Building and running.** The agent had no build tools; it wrote the module and stopped. `play.sh`, on the runner in the image of `CI / ost-bench`, applies the two patches, adds the module and its `CMakeLists.txt` change, then runs the shell blocks of `new-module.en.md` as they are written in the page (only `ostmymodule` replaced by the module's target, the server sent to the background, `CMAKE_BUILD_PARALLEL_LEVEL` set in the environment). `play.py` then drives the module through the protocol: `ML`, the focal length written by `SV`, the action, the result, the state, the error case. No agent needed a second message: every module built and ran on its first build.

## The tours

| Tour | Pages | `0002` it read | Build and protocol | Rows below (a row can group what the agent listed together) | Corrected or carried to `DEFECTS.md` | Refused |
|---|---|---|---|---|---|---|
| 1 | `.fr.md` | `c90aa96b…` | run 4649, every check passed | 17 | 9 | 8 |
| 2 | `.en.md` | `8f652493…` | run 4651, every check passed | 13 | 6 | 7 |
| 3 | `.fr.md` | `306d7c0d…` | run 4652, every check passed | 14 | 5 | 9 |
| 4 | `.en.md` | `343680b6…` | run 4652, every check passed | 9 | 2 | 7 |

**Criterion 5 is not held strictly.** Tour 4, the fourth and last allowed, reported two real but small gaps (`onAfterInit` and `onUpdateProperty` being optional; what a module logs when no INDI server is running), which were corrected after it. Its module built and ran, its other items are refusals, and nothing it reported blocked it, but the final text of the `0002` (`d725b3a6…`) was not itself read by a further agent. The brief stops at four tours and says not to declare the criterion held in that case.

Below, each row quotes the agent. "Module" in the refusals means a point of the module's own design that the statement leaves open, on which the documentation has nothing to say; the agent's choice was reasonable and the module works.

### Tour 1 (French pages, `0002` `c90aa96b…`, run 4649)

| The agent's words | What was done |
|---|---|
| « Sans résultat » : la documentation ne dit pas comment l'exprimer. `isNull`/`nullable` ne servent qu'aux listes de valeurs, et le dump écrit toujours `value` pour un float. | Corrected: `properties` (a numeric element always has a value; "no value" is a value the module defines). |
| Pas de `min` sur la focale, volontairement : avec `min`, la base refuserait 0 ou un négatif et garderait l'ancienne focale ; l'erreur demandée ne se produirait jamais. | Corrected: `properties` now says `min` and `max` are enforced. The choice itself is the module's and stands. |
| État initial : rien n'est spécifié. Avant le premier calcul, `signals` reste à veille, avec une description vide. | Corrected: `skeleton` says what `signals` holds before the first `setStateEvent`; checked by `play.py` (`state.initial`). |
| Résultat périmé : changer la focale, ou charger un profil, ne touche pas au résultat jusqu'au prochain `compute`. | Refused, module: the statement does not ask for it. |
| `SA` sur `actions` : je le traite comme `SV`, sinon le bouton resterait allumé. `dummy` ne traite que `SV`, mais le modèle de données dit que `SA` fonctionne aussi. | Corrected: `events` says the web interface sends `SV`, and what an `SA` would do. |
| Noms : `telescope`, `focallength`, `result`, `maxexposure` et les noms d'événements sont de moi. | Refused, module: names are free. |
| Profil : la focale est enregistrée dans les profils (`hasprofile`), ce que la demande ne précisait pas. | Refused, module. |
| Paquets : j'ai ajouté le module à `OST_RUNTIME_TARGETS`, en supposant qu'un vrai module doit être livré, contrairement à `dummy`. | Refused: `new-module` says what the list is for; shipping is the module author's choice. |
| Traductions : je n'en ai pas ajouté (facultatif selon la doc). | Refused: the documentation says it is optional and the agent followed it. |
| Une focale infinie… Une focale extrêmement petite… La focale NaN | Refused, module: edge cases of this module's arithmetic. |
| Les pages disent de ne pas mettre de `Q_INIT_RESOURCE` ni de chemin d'inclusion. Pourtant `focus` et `planner` appellent `Q_INIT_RESOURCE`, et `CMakeLists.txt:64` a un chemin d'inclusion pour `dummy`. J'ai suivi la documentation. | Corrected: `new-module` says those lines exist and are not needed by a new module; the build of each tour confirms it. |
| Le commentaire de `setMin` dans `elementtemplate.h` dit que la validation n'est pas activée ; le code l'active. La doc du module ne dit pas non plus qu'une valeur hors bornes est refusée. | `DEFECTS.md` 17 (a comment of the base, not corrected); the second half corrected by `properties`. |
| `structure.fr.md` donne `0` comme règle par défaut, le code `Any` (2). `properties.fr.md` signale déjà cet écart. | Refused: `dev-client` is out of scope (`DEFECTS.md` 14), and `properties` already states what the code does. |
| Le modèle d'en-tête de `new-module.fr.md` ne montre pas `onExternalEvent`, et son niveau d'accès varie : `protected` dans `dummy`, `public slots` dans `meteo`. | Corrected: `new-module` says where the handlers go, following `dummy.h`. |
| Dériver d'`IndiModule`, comme la doc l'impose, fait apparaître aussi les propriétés `server`, `serveractions`, `devicesactions` et `startup` chez les clients. | Corrected: `pitfalls` says so, and that a module with no device can ignore them. |
| Sans `min`/`max`, le dump envoie `min: 0, max: 0`, et l'interface web les recopie sur son champ numérique. | `DEFECTS.md` 18 (the base and the front are out of scope) and a trap in `pitfalls`, read in the code, not run. |
| Le commit `05aa1ef0` cité par `pitfalls.fr.md` est invérifiable ici, l'arbre n'étant pas un dépôt git. | Refused: an artefact of the tour's tree, which had no `.git`. Tour 4 had one and was checked. |

### Tour 2 (English pages, `0002` `8f652493…`, run 4651)

| The agent's words | What was done |
|---|---|
| **`#include "version.cc"` is missing:** `skeleton.en.md` calls its constructor block "the part to copy", and it uses `Version::…`, but no page shows this include. I found it in `dummy.cpp`. | Corrected: `skeleton` names the include. |
| **`min` without `max` is a trap:** either one alone turns on checking against the other's default of `0`, so `"min": 1` alone refuses every value. The docs only say the bounds are enforced. | Corrected: `properties`. |
| **`max()` truncates:** `max()` returns `int` even for a float element (`elementtemplate.h:299`), so a dumped float `max` loses its decimals. | Corrected: a line in `pitfalls`; `DEFECTS.md` 18 for the base. |
| **Actions in JSON:** the docs say `actions` is "created by `giveMeAnActions`", and `dummy` adds its buttons in C++. Nothing says declaring it in JSON is fine, and the property that call creates does not get the at-most-one rule. | Corrected: `events` says `giveMeAnActions` sets no rule, and that the property can be declared in JSON. |
| **Nullable elements:** `setNull`, `isNull` and `setNullable` exist on numeric elements, which seems to contradict "no way to publish no value". | Corrected: `properties` says those functions concern lists of values and a client does not see them. |
| **`format` is barely specified:** … The web UI counts the characters after the dot, so `%.2f` gives 2 decimals by luck and `navigator.json`'s `%.1f` also gives 2. | Corrected: `properties` says how the web interface reads `format`. |
| **`rule` default contradiction:** the data model page says `0`, while the properties page and the code say `Any` (2). | Refused: `dev-client` is out of scope (`DEFECTS.md` 14). |
| **`ee` contradiction:** the server-messages page describes per-element `ee` messages, but the events page says only `ea` goes out. | Refused: `dev-client` is out of scope (`DEFECTS.md` 16), and `events` states what the code does. |
| **Taken on trust:** `Q_INIT_RESOURCE` not being needed is the docs' claim, and only a real build and run can confirm it. | Refused: the build and run of this tour and the others confirm it (no module called it). |
| **Pitfalls commit:** that page is tied to commit `05aa1ef0`, and with no git metadata here I can't tell whether this tree matches it. | Refused: same artefact as tour 1. |
| **Missing page:** `dev-server/` has no `_index.en.md`, only de, es, fr and it. | Carried to `DEFECTS.md` 19: `dev-server` is out of scope. |
| **Translations:** the `ost_*.ts` files mention existing modules. I added no entries because the docs say they are optional. | Refused: as tour 1. |
| When the error happens, after a new focal length, "no result" as `0`, default focal length, bad input, no limits, profiles, packages, `SA` on the button, the names, no template. | Refused, module; each is a choice the statement leaves open. "No result" and the limits are the agent applying `properties`, corrected at tour 1. |

### Tour 3 (French pages, `0002` `306d7c0d…`, run 4652)

| The agent's words | What was done |
|---|---|
| `signals` n'apparaît pas dans les pages `dev-client` en français, et les valeurs numériques envoyées pour `state` ne figurent pas dans les pages du module. Je les ai lues dans `common.h`. | Corrected: `skeleton` gives the integers a client reads. |
| `getFloat` et `getEltFloat` ne sont pas présentés : les exemples utilisent surtout `getInt`, `getEltInt` et `getEltBool`. | Corrected: `events` lists the reading and element functions by type. |
| Les fichiers d'aide (`getHelpContent` cherche `:<Classe>.<langue>.md`) ne sont pas mentionnés dans « Créer un module ». | Corrected: `new-module` says nothing reads them at this commit (`DEFECTS.md` 13). |
| Le bloc CMake de `dummy` n'a pas de dépendance à `generate_version`, alors que `version.cc` est généré. | Corrected: `skeleton` says the file is generated before the modules that link `ostindimodule`; confirmed by each tour's build. |
| Noms des clés `parms` et `result` : choisis par moi. La doc ne dit pas quels noms sont réservés. | Corrected: `properties` lists the keys the base uses and says a module with no role can use one like `parms`. |
| `structure.fr.md` donne `rule` à 0 par défaut alors que le code applique `Any`. | Refused: as tour 1. |
| Les pièges sont datés du commit `05aa1ef0`, invérifiable ici (pas de dépôt git). | Refused: same artefact. |
| Pas de `min`/`max` sur la focale. La doc conseille de les déclarer… | Refused, module: its choice; the documentation says what bounds do. |
| « Sans résultat » est représenté par 0. | Refused, module, applying `properties`. |
| Changer la focale ne fait rien avant le prochain `compute`. | Refused, module. |
| Un `compute` qui redonne la même valeur ne republie pas `result` (règle de `setValue`). | Refused: the documented behaviour (`events`), which the agent applied correctly. |
| `nan` et `inf` … une focale positive quasi nulle … | Refused, module. |
| Focale non enregistrée dans les profils ; Module ajouté aux paquets ; `compute` par `SA` ; `format` à `%.2f` | Refused, module. |
| Comme la doc l'impose, le module dérive de `IndiModule`. Il expose donc aussi `server`… et tentera de se connecter à INDI au démarrage. | Refused: documented since tour 1; the agent reports it, as asked, without being confused by it. |

### Tour 4 (English pages, `0002` `343680b6…`, a git checkout, run 4652)

| The agent's words | What was done |
|---|---|
| **Unclear:** the docs never say outright that `onAfterInit` and `onUpdateProperty` are optional. I confirmed there are no pure virtuals and skipped both. | Corrected after the tour: `new-module` says none is mandatory. |
| **Unclear:** the docs say every module connects to INDI at start, but not what a device-less module logs when no INDI server is running. | Corrected after the tour: `pitfalls` says it logs `Couldn't connect to Indi server` every two seconds (`libs/indimodule.cpp:243` and `:364`). |
| **Probably wrong:** `pitfalls` says a float's `max` is sent as an integer and loses its decimals. `libs/utils/elementjsondumper.cpp:117` sends the double; only the int case casts to `qlonglong`. | Refused: the documentation is right. `max()` itself returns `int` (`libs/model/element/elementtemplate.h:299`), so the dumper receives the truncated value. |
| **Possibly stale:** `pitfalls` is dated to commit `05aa1ef0`, older than HEAD. | Refused: `05aa1ef0` is the base the patches apply to; HEAD here is that base plus the two patches. |
| "No result": … the docs say a numeric element cannot be empty, so I publish `0`. | Refused, module, applying `properties`. |
| No `min`/`max` on the focal length. | Refused, module, applying `properties` and `pitfalls`. |
| Stale result; Republishing; Profiles; Packaging; Key and event names; `SA` on the button; Tiny focal lengths. | Refused, module. Republishing is the documented `setValue` behaviour. |
| I did not update the README module table or user documentation, and left `CHANGELOG.md` alone because it looks generated from commits. | Refused: outside the module's needs; the statement asks for the module. |
| Questions: how should "no result" look; clear the result on a new focal length; profiles; packages. | Refused, module: the statement's choices, already above. |
