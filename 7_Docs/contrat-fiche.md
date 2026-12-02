# Contrat de la fiche de la monture

**Date** : 2026-10-23
**Dernière révision** : 2026-10-24
**Statut** : actif — tenu par la brique de l'anneau 1 `cyclops-fiche` (`4_Firmware/fiche/`)
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-enregistrement.md`, `4_Firmware/fiche/README.md`
**Dérivé de** : dans l'atelier, tenus hors de ce dépôt : `plans/architecture-fonctionnelle.md` (actif ; §§ 2, 3.5 à 3.9,
3.12, 5, 6, 7, 12), `plans/architecture-cible.md` (historique ; ses §§ 3, 4 et 7, que l'architecture active cite),
`spec.md` (§ Cyclops gère TeenAstro), `ready-room/2026-10-22-synthese-exterieure-cyclops-guidage.md` (§ 6.3, § 11),
`scratchpad.md` (2026-10-23, 00:14, 00:52, 02:54) ; les décisions de l'architecte du 2026-10-23 (ticket #340) ; dans ce
dépôt, `7_Docs/contrat-teenastro.md` (§§ 3.1 et 3.2 : les lectures de la configuration, l'angle moteur),
`7_Docs/contrat-socket-liaison.md` (§ 10.7 : la règle des versions), `7_Docs/contrat-camera-solveur.md` (§ 2.5 : le
couple), `4_Firmware/pec/README.md` (les raies), `4_Firmware/record/README.md` et `4_Firmware/collector/README.md`
(les enregistrements), `4_Firmware/liaison/src/time.rs` (l'écriture atomique)

## 0. Lire ce contrat

**Ce qu'est la fiche.** Le modèle de la monture, tenu comme une donnée : pour chaque axe, sa chaîne d'étages et ses
termes, avec leur valeur, leur incertitude, leur provenance, leur statut, leur effet et leur domaine de validité ; plus
les prescriptions à l'utilisateur et les réglages proposés pour la carte. « Le modèle est une donnée au centre. C'est une
fiche versionnée, avec un seul écrivain, la caractérisation. Tout le reste la lit » [H 2026-10-23, architecture
fonctionnelle § 2, règle 1 ; `scratchpad.md` 2026-10-23 02:54, « Validé par l'humain »].

**Qui il lie.**
- **L'écrivain** : la caractérisation (architecture fonctionnelle § 3.5), seule. Elle écrit **tous** les champs de ce
  contrat ; la colonne « d'après » des tables dit de quelle entrée elle tire chacun.
- **Les lecteurs** (§ 9) : la boucle (§ 3.7), le pointage (§ 3.8), la veille (§ 3.9), le rendu (§ 3.12), et la
  caractérisation elle-même, qui lit la version précédente pour écrire la suivante. Dans les tables, ils sont notés
  **B**, **P**, **V**, **R** et **C**.
- **Personne d'autre n'écrit une fiche.** La boucle ne l'écrit jamais : en fin de session, son état de travail part à
  l'enregistrement, et la caractérisation décide [H 2026-10-23, architecture fonctionnelle § 3.7].

**Le format est le contrat entre les deux cœurs.** La caractérisation identifie les termes en lot, la boucle suit en
ligne les mêmes termes ; si chacune définissait la forme d'un terme, elles divergeraient sans que personne ne le voie
(architecture cible § 2.1). Ce contrat est donc la seule définition de la forme d'un terme. **Il ne partage pas de code** :
le type d'un terme vit dans la brique qui le consomme, et l'anneau 2 convertit (architecture fonctionnelle § 6, règle 5
du noyau). La brique de l'anneau 1 qui lit et écrit ce format est `cyclops-fiche` (§ 15).

**Marques.**
- Sans marque : lu dans la source citée.
- **[H]**, **[A]** : une décision de l'humain, de l'architecte, recopiée de sa source avec sa date.
- **[décision 1]** à **[décision 5]** : les décisions de l'architecte du 2026-10-23 pour ce contrat (ticket #340) ; elles
  ferment les « à trancher » de l'architecture cible § 7.
- **[D]** : déduit de ce qui a été lu ; le raisonnement est donné.
- **[I]** : un choix de ce contrat, là où les sources laissent le comment ouvert ; son motif est donné. Le ticket qui
  code peut le contester, en le disant.
- **[à écrire `nom`]** : le test que le ticket qui code devra écrire (§ 15).
- **[test `nom`]** : le test qui le tient, dans `4_Firmware/fiche/` (§ 15).

**Les unités.** « Sa valeur, en SI à l'intérieur (radians, secondes) » (architecture cible § 7) : un angle est en
radians, une durée en secondes, une fréquence en hertz, une masse en kilogrammes, une longueur en mètres, un couple en
newtons-mètres, une température en kelvins. Le nom d'un champ numérique porte son unité (`_rad`, `_s`, `_hz`, `_kg`,
`_m`, `_n_m`, `_n_m_per_rad`, `_k`). Les secondes d'arc et les pixels sont ceux du rendu, sauf l'effet en pixels, que la
caractérisation calcule elle-même (§ 5.3). **Deux exceptions, voulues** [I] : le nombre d'onde d'une raie est en cycles
par tour moteur, comme dans `cyclops-pec` (`4_Firmware/pec/README.md`, « Inputs and outputs ») ; et les valeurs de la
configuration de la carte, comme celles d'un réglage, restent dans les unités de la carte (§ 5.5, § 8). Un lecteur qui
« corrigerait » l'une ou l'autre en SI casserait l'égalité exacte sur laquelle elle repose.

## 1. La fiche en une page

Un document JSON par version (encodé en UTF-8), dont la racine est un objet :

| Champ | Type | Sens | § |
|---|---|---|---|
| `format` | chaîne, `"cyclops-fiche"` | ce qu'est le fichier | 10.4 |
| `format_version` | chaîne `"<majeure>.<mineure>"`, `"1.0"` ici | la version du format | 10.4 |
| `mount` | objet | la monture que décrit la fiche | 3 |
| `lineage` | objet | ce dont cette version est la fonction : sa parente, l'algorithme, les enregistrements, la déclaration, le budget, l'échelle de la caméra | 3 |
| `axes` | objet, `axis1` et `axis2` | le rôle de chaque axe et sa chaîne d'étages | 4 |
| `terms` | liste d'objets | les termes du modèle | 5, 6 |
| `prescriptions` | liste d'objets | les actions proposées à l'utilisateur | 7 |
| `settings` | liste d'objets | les réglages proposés pour la carte | 8 |

**La fiche est en JSON** : le code la lit telle quelle [décision 1]. Les documents pour les humains et les agents — le
format pour le maker, le guide de l'agent, le rapport rendu (architecture cible § 7) — viendront avec le rendu, pas avec
ce contrat. JSON n'a pas de commentaire : une fiche ne porte donc pas d'en-tête LCARS, et sa date est celle de ses
enregistrements (§ 3).

**Une fiche par monture ; la validité se porte terme par terme** [décision 3] : changer de caméra ne fait pas tomber
l'erreur périodique de la vis sans fin (§ 5.5).

## 2. Les règles de forme

Elles valent pour tout objet de la fiche. Ce sont elles qui rendent impossibles les lectures que la prose se contenterait
d'interdire.

1. **« Non mesuré » et « non identifiable » ne s'écrivent jamais zéro** [H 2026-10-23, architecture cible § 7 ;
   décision 4]. Dans la forme :
   - un terme `not_measured` ou `not_identifiable` **n'a pas** de clé `value`, `effect`, `remaining` ni `validity` :
     il n'y a aucun nombre à lire, donc aucun zéro possible (§ 5.2). Une fiche où ces clés sont présentes sous ces
     statuts est invalide, et refusée tout entière (§ 10.4) [test
     `a_not_measured_term_that_carries_a_value_is_refused`] ;
   - **`null` n'apparaît nulle part** dans une fiche. Ce qui peut manquer est un objet à discriminant `state`
     (`{"state": "not_measured"}`, `{"state": "unknown"}`, `{"state": "none"}`…), jamais un nombre absent, nul ou par
     défaut ;
   - **l'absence n'est pas une valeur** : chaque axe porte au moins un terme de chacune des sept sortes du catalogue
     (§ 6), au besoin `not_measured`, et chaque raie qu'attend la chaîne déclarée ou identifiée y figure (§ 6.2). Un
     terme qui manque est un défaut de la fiche, pas un terme nul [test `an_axis_without_a_kind_is_refused`] ;
   - un lecteur ne complète jamais un champ manquant par une valeur par défaut : un champ obligatoire absent rend la
     fiche invalide [I : `#[serde(default)]` sur une valeur suffirait à réintroduire le zéro].
2. **Une mesure porte son incertitude.** Toute grandeur mesurée est un objet `Mesure`,
   `{"est": <nombre>, "sigma": <nombre>}` : l'estimation et son incertitude-type (1σ), dans la même unité, `sigma`
   strictement positif et fini. Une valeur sans incertitude n'est pas une mesure ; une valeur déclarée ou configurée n'est
   pas une `Mesure` et se dit telle (`{"state": "declared", "value": 180}`).
3. **Les nombres sont finis** (JSON n'a ni `NaN` ni infini).
4. **Les identifiants sont stables d'une version à l'autre** : un terme, une prescription, un réglage garde son `id` tant
   qu'il désigne la même chose, pour que la boucle reprenne son état en ligne et que la caractérisation suive sa lignée.
   L'`id` d'un terme commence par son axe (`axis1.`, `axis2.`) ; il est unique dans la fiche.
5. **Chaque référence se résout dans la même version** : un enregistrement (`r1`), un étage (`s2`), un réglage, une
   prescription, un terme cités existent dans la fiche qui les cite. Une version se lit seule, sans sa parente.
6. **Les sortes ouvertes et les sortes fermées.** Une liste de valeurs marquée *ouverte* peut s'allonger en version
   mineure (§ 10.4) ; une liste *fermée* ne change qu'en version majeure, parce qu'un lecteur ne saurait pas quoi faire
   d'une valeur nouvelle.

## 3. La monture et la lignée

| Champ | Type, unité | Sens | D'après | Lu par |
|---|---|---|---|---|
| `mount.id` | chaîne, `[a-z0-9-]{1,64}` | l'identité de la monture ; le nom de son répertoire (§ 11) | la configuration de Cyclops (§ 13) | B P V R C |
| `mount.family` | `"eq"` ou `"altaz"` (fermée) | sa famille [H 2026-10-22, architecture cible § 3.1] | la déclaration de l'utilisateur, ou le type de monture de la carte | B P R C |
| `mount.variant` | `"dobson"` ou `"seestar"` (ouverte), en `altaz` seulement | le sous-modèle alt-az (architecture cible § 3.1) | la déclaration | R C |
| `lineage.parent` | `{"state": "none"}` (la première version) ou `{"state": "version", "sha256": <64 hexadécimaux>}` | la version parente [décision 2] | la version courante au début de la passe, ou celle que la réanalyse désigne (§ 10.1) | V R C |
| `lineage.algorithm` | `{"software": <chaîne>, "version": <chaîne>}` | le programme qui a produit la version, et sa version exacte : celle-ci désigne un code unique (un numéro et le commit, par exemple) [décision 2] | le programme lui-même | V R C |
| `lineage.recordings` | liste d'objets, au moins un, triée par `name` | les enregistrements dont la version est la fonction [décision 2] | les fichiers lus par la passe | V R C |
| `lineage.recordings[].id` | chaîne, `r1`, `r2`…, dans l'ordre des noms | le nom court que citent les termes | — | V R C |
| `lineage.recordings[].name` | chaîne | le nom du fichier, `session-<run>-<file>.cyrec` (`4_Firmware/collector/README.md`, « Names ») | le fichier | R C |
| `lineage.recordings[].bytes`, `.sha256` | entier ; 64 hexadécimaux | sa taille et la somme SHA-256 de ses octets : ce qui le désigne sans ambiguïté, quel que soit son format | le fichier | C |
| `lineage.recordings[].utc` | `{"state": "established", "first": <ISO 8601 UTC>, "last": <…>}` ou `{"state": "not_established"}` | la première et la dernière heure UTC que l'enregistrement établit (l'heure de la liaison, `contrat-socket-liaison.md` § 8) ; c'est la seule date d'une fiche | l'enregistrement | R |
| `lineage.declaration` | `{"state": "declared", "sha256": …}` ou `{"state": "none"}` | la déclaration de la chaîne par l'utilisateur, en option (architecture cible § 3.1), désignée par sa somme | la déclaration | C |
| `lineage.budget.holding` | `{"state": "given", "rms_rad": <rad>, "exposure_s": <s>}` ou `{"state": "none"}` | le budget de la tenue : l'écart RMS admis sur une pose de `exposure_s` | l'utilisateur (§ 13) | R C |
| `lineage.budget.pointing` | `{"state": "given", "peak_rad": <rad>}` ou `{"state": "none"}` | le budget du pointage : l'écart crête admis entre la position servie et le tube | l'utilisateur (§ 13) | R C |
| `lineage.imaging` | `{"state": "given", "scale_rad_per_px": <rad/px>}` ou `{"state": "none"}` | l'échelle de la caméra de l'utilisateur, pour l'effet en pixels (§ 5.3) | l'utilisateur, ou la caméra par INDI (§ 13) | R C |

**Pourquoi le budget et l'échelle sont dans la lignée** [D] : le verdict et l'effet en pixels sont calculés par Cyclops,
pas par le lecteur [H 2026-10-23, architecture cible § 7] ; ils dépendent du budget et de l'échelle ; la même fiche ne
peut donc sortir de la même entrée que si ces deux valeurs font partie de l'entrée. Un budget qui change appelle une
nouvelle version, sur les mêmes enregistrements (§ 10.1) : le rendu ne recalcule jamais un verdict.

**Ce qu'une version ne porte pas, exprès** [I] : ni l'instant où elle a été calculée, ni son rang, ni sa propre somme.
L'instant et le rang dépendent de quand et où la passe a tourné, pas de son entrée : ils casseraient la
reproductibilité (§ 10.3). Un fichier ne peut pas contenir sa propre somme : elle est son nom (§ 11).

## 4. Les axes et la chaîne d'étages

« Chaque axe est une chaîne d'étages typés : direct, courroie, engrenage droit, vis sans fin, harmonique. » La chaîne est
déclarée par l'utilisateur, en option ; sans déclaration, la caractérisation doit la faire ressortir [H 2026-10-22,
architecture cible § 3.1]. Les montures à friction sont hors cible, et le galet à friction sort du catalogue
[H 2026-10-23, `scratchpad.md` 00:52].

| Champ | Type, unité | Sens | D'après | Lu par |
|---|---|---|---|---|
| `axes.axis1`, `axes.axis2` | objet | les deux axes de la carte, dans son ordre (`7_Docs/contrat-teenastro.md` § 3.1, `:GXDS#`) | — | tous |
| `role` | `"ra"`, `"dec"` en `eq` ; `"az"`, `"alt"` en `altaz` (fermée) | ce que l'axe porte sur le ciel | `mount.family` | B P R |
| `chain.origin` | `"declared"`, `"identified"`, `"declared_verified"`, `"declared_contradicted"`, `"unknown"` (fermée) | d'où vient la chaîne : déclarée seule, identifiée par la mesure, déclarée et vérifiée, déclarée et contredite par la mesure, inconnue | la déclaration et la passe | V R C |
| `chain.stages` | liste d'objets, de l'arbre moteur à l'axe ; **absente si `origin` est `unknown`** | les étages, dans l'ordre | idem | B V R C |
| `stages[].id` | chaîne, `s1`, `s2`… | le nom que citent les termes ; `motor` est réservé à l'arbre moteur lui-même | — | B V R C |
| `stages[].type` | `"direct"`, `"belt"`, `"spur"`, `"worm"`, `"harmonic"` (ouverte) | le type de l'étage | idem | B V R C |
| `stages[].ratio` | `{"state": "declared", "value": <nombre>}` ou `{"state": "identified", "measure": Mesure}` | le rapport de l'étage, sans unité (tours d'entrée par tour de sortie) | idem | B V R C |
| `stages[].teeth` | `{"input": <entier>, "output": <entier>}`, en option | les dents (ou les filets, pour une vis) de l'entrée et de la sortie, quand elles sont connues : elles placent la raie d'engrènement | la déclaration | V R C |

**Une chaîne inconnue n'a pas de liste vide** [I] : `stages: []` se lirait « entraînement direct ». L'entraînement
direct est un étage `direct`, écrit.

**Ce que la chaîne place** (architecture cible § 3.1, « Ce que la chaîne change au réel ») : les raies sur l'angle
moteur (§ 6.2), la position du ressort mou (§ 6.4), la signature à l'inversion (§ 6.5). Le rapport total mesuré est un
terme (§ 6.1), pas un champ de la chaîne : la chaîne dit ce que sont les étages, le terme dit ce que la mesure trouve.

## 5. Le terme

### 5.1 Les champs communs

| Champ | Type, unité | Sens | D'après | Lu par |
|---|---|---|---|---|
| `id` | chaîne | son identité stable (§ 2, règle 4), par exemple `axis1.line.worm-1` | la passe, et la version parente | tous |
| `axis` | `"axis1"` ou `"axis2"` | l'axe qui le porte : chaque terme est **par axe** | — | tous |
| `kind` | une des sept sortes du § 6 (ouverte) | ce qu'il est | — | tous |
| `domain` | `"motor_angle"`, `"axis_position"`, `"scalar"` (fermée) | **son domaine** : indexé sur l'angle moteur, sur la position des axes, ou ni l'un ni l'autre ; fixé par sa sorte (§ 6) | — | B P V R |
| `attachment` | `{"state": "attached", "stage": <id>, …}` ou `{"state": "unattached"}` ; pour les sortes que le § 6 rattache à un étage | **son rattachement à la chaîne**, déclarée ou identifiée | la passe | B V R C |
| `status` | objet à discriminant `state` (§ 5.2) | son statut | la passe | tous |
| `value` | objet propre à sa sorte (§ 6) ; **sous `compensated`, `prescribed`, `reported` seulement** | sa valeur, en SI, et son incertitude | la passe | B P V R C |
| `effect` | objet (§ 5.3) ; mêmes statuts | son effet, déjà calculé, et son verdict | la passe | V R C |
| `remaining` | objet (§ 5.3) ; sous `compensated` seulement, et alors obligatoire | ce qui reste de son effet une fois compensé, ou `{"state": "not_measured"}` | la passe | V R C |
| `provenance` | objet (§ 5.4) ; sous tout statut sauf `not_measured` | d'où vient la valeur, ou la tentative | la passe | V R C |
| `validity` | objet (§ 5.5) ; mêmes statuts que `value` | son domaine de validité | la passe | B P V R C |

Les termes sont triés par `id` (§ 10.3).

### 5.2 Les cinq statuts

Les cinq statuts sont ceux de l'architecture cible § 7 ; la liste est **fermée**.

| `status.state` | Ce qu'il dit | Ses champs | `value`, `effect` |
|---|---|---|---|
| `compensated` | le terme est compensé, et **dit par qui** [décision 5] | `by` (fermée) : `"cyclops"` (l'anticipation de la boucle, ou la correction du pointage pour le résidu géométrique) ; `"board"`, avec `setting`, l'`id` du réglage qui le compense ; `"prescription"`, avec `prescription`, l'`id` de l'action de l'utilisateur qui le compense | présents ; `remaining` aussi |
| `prescribed` | une action de l'utilisateur le compenserait ; elle attend | `prescription` : l'`id` de la prescription | présents |
| `reported` | mesuré et rapporté, pas modélisé (architecture cible § 3.2, « Sinon, il est mesuré et rapporté ») | `why` (fermée) : `"below_budget"` (sous le budget) ou `"not_compensable"` (ni le logiciel ni une action prescrite ne l'atteint) | présents |
| `not_identifiable` | la mesure a été tentée, et ne le sépare pas d'un autre | `confounded_with` : liste non vide de `{"kind": "term", "term": <id>}` ou `{"kind": "effect", "effect": <code>}`, codes ouverts : `"stick_slip"` (le collé-glissé), `"refraction"`, `"polar_alignment"` (l'erreur de mise en station) — les ressemblances de l'architecture cible § 3.2 ; `needs` : ce qui manquerait pour l'identifier | **absents** |
| `not_measured` | aucune mesure ne l'a approché | `needs` : ce qu'il faudrait pour le mesurer | **absents** |

**`needs`** est une liste non vide d'objets, à discriminant `kind` (ouverte) : `{"kind": "sensor", "sensor":
"angle_sensor" | "accelerometer" | "gyro"}` (architecture cible § 4) ; `{"kind": "protocol", "protocol": <id>}`, un
protocole de la caractérisation, nommé par elle (§ 13) ; `{"kind": "coverage", …}`, une région du ciel ou un côté du
méridien qui manque (`"pier_side": "east" | "west"`) ; `{"kind": "sky"}`, une nuit claire ou une cible fixe. C'est ce
que le rendu reformule pour dire « non identifiable, avec ce qui manquerait » (architecture cible § 7) : il ne
l'invente pas.

**Ce qui lie les statuts aux autres objets** [I] :
- `compensated` par `board` cite un réglage **`validated`** ; par `prescription`, une prescription **`applied`**. Tant
  que le réglage n'est que proposé ou essayé, ou la prescription seulement proposée, le terme garde le statut qui tient
  sans eux (souvent `prescribed`, ou `reported`) ; c'est le réglage ou la prescription qui cite le terme
  (`justification.terms`, §§ 7 et 8) ;
- `compensated` et `prescribed` ont un verdict `above` : un terme n'entre dans le modèle que s'il est au-dessus du budget
  à la cible (architecture cible § 3.2, le critère d'entrée [A 2026-10-22]) ; `reported` pour `below_budget` a un
  verdict `within`. Sans le budget voulu (`no_budget`), le critère d'entrée ne se juge pas : la caractérisation donne
  le statut sans lui, et le rendu montre le verdict `no_budget` tel qu'il est, sans en inventer un.

### 5.3 L'effet et le verdict

« Son effet, déjà calculé : en ″ sur le ciel, et en pixels de la caméra de l'utilisateur, avec un verdict par rapport au
budget » (architecture cible § 7) ; « le verdict et les prescriptions sont calculés par Cyclops. Le lecteur les
reformule, il n'interprète pas » [H 2026-10-23, architecture cible § 7].

| Champ | Type, unité | Sens |
|---|---|---|
| `sky_peak_rad` | nombre ≥ 0, rad | l'écart crête que le terme cause seul sur le ciel, non compensé, dans la pire posture de son domaine ; sa définition par sorte est au § 6 |
| `sky_rms_rad` | nombre ≥ 0, rad, ≤ `sky_peak_rad` | son écart RMS, sur la même base |
| `pixels` | `{"state": "computed", "peak": <px>}` ou `{"state": "no_scale"}` | `sky_peak_rad / lineage.imaging.scale_rad_per_px` ; `no_scale` si l'échelle est `none` |
| `verdict` | `{"state": "judged", "budget": "holding" \| "pointing", "result": "above" \| "within"}` ou `{"state": "no_budget"}` | contre `budget.holding` : `sky_rms_rad` comparé à `rms_rad` ; contre `budget.pointing` : `sky_peak_rad` comparé à `peak_rad`. Le résidu géométrique se juge contre le pointage, toutes les autres sortes contre la tenue ; `no_budget` si le budget voulu est `none` |

**`remaining`** a la même forme, plus `"state": "measured"` ; ou il vaut `{"state": "not_measured"}` quand la
compensation n'a pas encore été mesurée en jeu. « La fiche dit ce qui en reste » (architecture fonctionnelle § 3.7) : un
reste non mesuré n'est pas un reste nul.

**En secondes d'arc** : le rendu convertit (`1″ = π / 648 000 rad`) ; la fiche n'a pas de champ en ″ [I : une seule
unité à l'intérieur, une seule source pour chaque nombre].

### 5.4 La provenance

« Sa provenance : les sources (carte, ciel, capteurs et leur plancher), la session, la charge (à vide ou en charge), le
courant, la température » (architecture cible § 7).

| Champ | Type, unité | Sens |
|---|---|---|
| `provenance.recordings` | liste non vide d'`id` de `lineage.recordings` | les sessions qui ont produit la valeur, ou la tentative |
| `provenance.protocol` | chaîne | le protocole de la caractérisation qui l'a mesurée, nommé par elle (§ 13) |
| `provenance.sources` | liste non vide d'objets | les sources : `{"kind": "board"}` (la carte, le pas commandé et lu) ; `{"kind": "sky", "floor_rad": …}` ; `{"kind": "angle_sensor", "floor_rad": …}` ; `{"kind": "accelerometer", "floor_m_per_s2": …}` ; `{"kind": "gyro", "floor_rad_per_s": …}` (ouverte). Le plancher est celui que le capteur a mesuré, posé immobile, avant de servir [A 2026-10-23, architecture cible § 4] ; c'est un enregistrement de la source du capteur, avec sa fenêtre, où l'immobilité de la monture se vérifie : `7_Docs/contrat-enregistrement.md` § 7 |

*Remplace « Le plancher est celui que le capteur a mesuré, posé immobile, avant de servir [A 2026-10-23, architecture
cible § 4] » : renvoi au contrat de l'enregistrement (#353), qui dit où est le plancher et comment son immobilité se
vérifie.*

**La charge, le courant et la température** sont au § 5.5, dans les valeurs de configuration à la mesure : une seule
place pour chacune [I]. Ils y servent deux fois : comme provenance, et comme domaine de validité.

### 5.5 La validité : la configuration, terme par terme

« L'empreinte : la fiche ne vaut que pour la configuration qui l'a produite (le courant, le rapport, le micropas, le
sens, l'optique, la caméra, la charge, la température). Hors d'elle, l'anticipation perd son poids et la contre-réaction
reprend la main » (architecture fonctionnelle § 3.7). **Cette configuration se vérifie terme par terme** [décision 3] :
chaque terme dit de quelles variables il dépend et quelles étaient leurs valeurs à la mesure ; une variable qui change
ne fait sortir de leur domaine que les termes qui en dépendent. C'est une précision de l'architecture, pas un écart
(décision 3).

| Champ | Type | Sens |
|---|---|---|
| `validity.depends_on` | liste d'objets ; vide si le terme ne dépend d'aucune variable | les variables dont dépend la valeur, le reste ou le statut du terme |
| `depends_on[].variable` | un nom de la table ci-dessous (ouverte) | la variable |
| `depends_on[].axis` | `"axis1"` ou `"axis2"` ; présent si et seulement si la variable est par axe | l'axe de la variable |
| `depends_on[].at_measure` | `{"state": "known", "equals": V}`, `{"state": "known", "one_of": [V, …]}`, `{"state": "known", "range": [min, max]}` ou `{"state": "unknown"}` (fermée) | la valeur à la mesure : une valeur ; les valeurs mesurées une à une (le courant de l'erreur au pas complet, § 6.3) ; un intervalle, pour une variable continue ; ou inconnue à la mesure |

**Les variables de configuration** [décision 3 ; les autres lignes : I]. `V` a la forme de la colonne « Valeur », celle
que publie la source de la valeur courante : l'égalité se juge sur cette forme, exactement. La valeur **à la mesure** se
lit dans l'enregistrement, jamais en direct ; d'où chaque variable la tient, et ce que sa source doit encore publier :
`7_Docs/contrat-enregistrement.md` § 5.
*Remplace « l'égalité se juge sur cette forme, exactement. » : renvoi au contrat de l'enregistrement (#353).*

| `variable` | Par axe | Valeur `V` | Unité | La valeur courante, d'où | Pourquoi elle est là |
|---|---|---|---|---|---|
| `current` | oui | `{"low_ma": n, "high_ma": n}` | mA, ceux de la carte | `:GXCS#`, octets du moteur (`contrat-teenastro.md` § 3.1), par la liaison (à venir) | le courant [décision 3] ; l'erreur au pas complet et le collé-glissé en dépendent [H 2026-10-23, spec, les gardes] |
| `reduction` | oui | entier, la réduction × 1000 | — | `:GXMGR#`, `:GXMGD#` | le rapport [décision 3] |
| `steps_per_turn` | oui | entier | pas par tour | `:GXMSR#`, `:GXMSD#` | le rapport, côté moteur ; place les raies du moteur |
| `microsteps` | oui | entier, l'exposant (2ⁿ micropas par pas) | — | `:GXMMR#`, `:GXMMD#` | les micropas [décision 3] |
| `reversed` | oui | booléen | — | `:GXCS#`, bit 0 des drapeaux | le sens [décision 3] : il retourne le signe de l'angle moteur |
| `silent` | oui | booléen | — | `:GXCS#`, bit 1 des drapeaux | le mode silencieux du driver, que lit la même configuration [I : il change l'erreur au pas complet comme le chopper] |
| `chopper` | oui | à fixer quand `0008` entrera au CT | — | `0008` (architecture fonctionnelle § 5 ; pas encore au CT) | le chopper [décision 3] |
| `phase_table` | oui | `"none"`, ou la somme SHA-256 de la table chargée | — | TeenAstro #104, en option, quand il viendra | la table de phase de la carte [décision 3] |
| `backlash_setting` | oui | `{"arcsec": n, "rate": n}` | ″ et × sidéral, ceux de la carte | `:GXMBR#`/`:GXMBD#`, `:GXMbR#`/`:GXMbD#` | [I] le rattrapage que fait la carte change le jeu que voit le ciel |
| `driver` | non | `{"axis_driver": n, "board": n}` | — | `:GVb#`, `:GVB#` (`contrat-teenastro.md` § 3.1) | [I] le driver fait l'erreur au pas complet |
| `optics` | non | chaîne | — | la déclaration de l'utilisateur (§ 13) | l'optique [décision 3] : la flexion et la charge |
| `camera` | non | chaîne | — | la déclaration, ou INDI (§ 13) | la caméra de l'utilisateur [décision 3] |
| `finder` | non | chaîne, le couple du chercheur | — | l'état de la caméra, `couple` (`contrat-camera-solveur.md` § 2.5) | [I] la flexion différentielle chercheur–tube entre dans le résidu (synthèse extérieure § 6.1) |
| `load` | non | chaîne, l'identifiant de la charge, lest prescrit compris | — | la déclaration (§ 13) | la charge [décision 3] |
| `temperature` | non | nombre | K | aucune source aujourd'hui (§ 13) | la température [décision 3] ; « la température dans l'empreinte (l'HD chauffe) » (synthèse extérieure § 11.6) |

**Les dépendances que chaque sorte déclare au moins** [I : sans ce plancher, l'écrivain pourrait les omettre, et un terme
paraîtrait valide partout] : la raie, `reversed` et `load` ; l'erreur au pas complet, `current`, `microsteps`,
`steps_per_turn`, `silent`, `chopper`, `phase_table`, `driver`, `temperature` ; la raideur, `load` et `temperature` ;
le jeu, `backlash_setting`, `reversed`, `load` ; la résonance, `load`, `optics`, `camera` ; le résidu géométrique,
`optics`, `camera`, `finder`, `load`, `temperature` ; le rapport, `reduction` et `steps_per_turn` : sa valeur est un fait
mécanique, mais son effet est l'écart au rapport configuré (§ 6.1). La caractérisation en ajoute quand la mesure le
montre.

**Le domaine de représentation.** Pour un terme `axis_position`, la région couverte par ses nœuds (§ 6.7), et le côté
du méridien, font aussi partie du domaine : hors d'elle, il est hors domaine, et rien ne s'extrapole [I]. Pour un terme
`motor_angle`, l'angle moteur est périodique : tout l'angle est couvert.

**Ce qu'un lecteur juge** (le même jugement pour tous ; § 9 dit ce que chacun en fait) [I] :
1. `known` : la valeur courante de la variable doit valoir `equals`, être dans `one_of`, ou dans `range` (bornes
   comprises). Sinon le terme est **hors domaine**.
2. **Valeur courante inconnue** (aucune source, ou la source ne l'a pas encore publiée) alors qu'elle était connue à la
   mesure : hors domaine. On ne suppose pas qu'elle n'a pas changé.
3. **`unknown` à la mesure** : la dépendance ne peut pas se vérifier ; le terme n'en sort pas de son domaine, et le
   rendu la montre « non vérifiée ». Sans quoi, faute de thermomètre, tout terme qui dépend de la température serait
   hors domaine à jamais ; c'est la veille qui voit alors un modèle qui n'explique plus (§ 9).
4. **Un nom de variable inconnu du lecteur** (une mineure plus récente, § 10.4) : hors domaine. Il ne sait pas le
   vérifier.

[test `a_change_of_current_takes_out_only_the_terms_that_depend_on_it`, `a_change_of_camera_leaves_the_worm_line_in_its_domain`]

## 6. Le catalogue des termes

Il permet de représenter chaque terme de la table de l'architecture cible § 3.2 [A 2026-10-22], plus l'erreur au pas
complet selon le courant et la température (architecture fonctionnelle § 3.5) et le résidu géométrique selon la position
des axes (architecture fonctionnelle § 3.5 ; synthèse extérieure § 6.3, « le mécanique est indexé sur l'angle moteur, le
résidu géométrique sur la position des axes et la température »).

| Terme de la source | `kind` | `domain` | Rattaché à | Se compense par (architecture cible § 3.2) | § |
|---|---|---|---|---|---|
| Rapport réel | `ratio` | `scalar` | l'axe entier | l'écriture dans la carte : un réglage (§ 8) | 6.1 |
| Raies | `line` | `motor_angle` | un arbre, un engrènement, une onde | l'anticipation de la boucle | 6.2 |
| Raies du micropas (harmoniques 2 et 4 de la période électrique), l'erreur au pas complet selon le courant et la température | `full_step_error` | `motor_angle` | `motor` | le réglage du courant et du chopper ; ce qui en reste est rapporté (architecture fonctionnelle § 3.7) | 6.3 |
| Raideur et sa non-linéarité | `stiffness` | `scalar`, fonction du couple | l'étage du ressort mou | les bornes de la loi ; la précharge prescrite | 6.4 |
| Jeu, hystérésis | `backlash` | `scalar` | l'étage du jeu | le rattrapage de la carte, et ce que la boucle en apprend | 6.5 |
| Résonance | `resonance` | `scalar` | l'axe | la borne haute de la bande | 6.6 |
| Flexion, gravité ; le résidu géométrique | `geometric_residual` | `axis_position` | l'axe, sur la posture des deux | le résidu, appris sur le ciel | 6.7 |

**Le modèle rigide n'y est pas** : T, le cône, la non-perpendicularité sont à TeenAstro (synthèse extérieure § 6.3, le
modèle « ciel rigide » ; architecture fonctionnelle § 1, la séparation dure [H 2026-10-23]).

### 6.1 `ratio` — le rapport réel

| Champ de `value` | Type, unité | Sens |
|---|---|---|
| `motor_turns_per_axis_turn` | Mesure, sans unité | tours de l'arbre moteur par tour d'axe, mesurés : l'angle parcouru sur le ciel contre les pas comptés, sans le temps (architecture fonctionnelle § 11) |

**Effet** : la dérive que cause l'écart relatif entre le rapport configuré dans la carte (`reduction / 1000`) et le
rapport mesuré, à la vitesse sidérale d'axe (2π rad par 86 164,0905 s), sur une pose de `budget.holding.exposure_s` :
`sky_peak_rad` en fin de pose, `sky_rms_rad = sky_peak_rad / √3`. Sans budget de tenue, sur 300 s [I].

### 6.2 `line` — une raie sur l'angle moteur

L'erreur périodique d'un axe est une fonction de l'angle de son arbre moteur φ, une somme de raies
`A·sin(k·φ + ψ)`, où k est en cycles par tour moteur, pas un entier en général (`4_Firmware/pec/README.md`, en tête).

| Champ | Type, unité | Sens |
|---|---|---|
| `attachment` | `{"state": "attached", "stage": <id ou "motor">, "part": …, "harmonic": <entier ≥ 1>, "expected_k": <nombre>}` ou `{"state": "unattached"}` | l'organe qui la porte : `part` (ouverte) vaut `"input_shaft"`, `"output_shaft"`, `"meshing"` (l'engrènement : `teeth.input` par tour d'entrée) ou `"wave"` (l'onde d'une harmonique : 2 par tour de son générateur, architecture cible § 3.1) ; `expected_k` = `harmonic` × les tours de cet organe par tour moteur, que la chaîne donne. `unattached` : trouvée à l'aveugle, pas encore reliée à la chaîne |
| `value.k` | Mesure, cycles par tour moteur | le nombre d'onde trouvé |
| `value.amplitude_rad` | Mesure, rad d'axe | la demi-crête à crête, côté sortie |
| `value.phase_rad` | Mesure, rad, dans (−π, π] | la phase ψ, à l'origine que dit `phase_origin` |
| `value.phase_origin` | `{"state": "session", "recording": <id>}` ou `{"state": "electrical"}` (fermée) | l'origine de l'angle à laquelle la phase se rapporte (ci-dessous) |
| `value.nonrepeatable_rad` | Mesure, rad, en option | la part non répétable de la raie, mesurée d'un tour à l'autre (synthèse extérieure § 11.6, point 3) |

**La phase n'est pas transférable d'une session à l'autre, et c'est voulu** [D, puis I]. L'angle moteur que tient
Cyclops est continu, « à une constante près » : la carte réécrit `pos` sans un pas à chaque sync, au retour à la maison
et au démarrage (`7_Docs/contrat-teenastro.md` § 3.1, faits 2 et 3 ; § 3.2). Une phase rapportée à l'origine d'un
enregistrement (`session`) ne vaut que pour l'angle de cet enregistrement : dans une autre session, un lecteur garde k et
l'amplitude, et tient la phase pour inconnue — la boucle la retrouve en ligne, puisqu'elle suit la phase de ses raies
(architecture fonctionnelle § 3.7). `electrical` rapporte la phase à la phase électrique du driver, absolue modulo la
période électrique ; elle ne vaudra que pour une raie dont k est un multiple de `steps_per_turn / 4`, et que lorsque la
carte la publiera (`0007`, la phase moteur, architecture fonctionnelle § 5 ; pas encore au CT). Un lecteur qui
appliquerait telle quelle une phase `session` d'une autre nuit poserait l'anticipation à contre-phase.

**Chaque raie attendue figure** (§ 2, règle 1) : pour une chaîne connue, au moins le premier harmonique de l'arbre
d'entrée de chaque étage, et l'onde de chaque harmonique. « Une raie attendue qui manque est une alarme » (architecture cible § 3.1) : la
veille la lit sur `expected_k`.

**Effet**, sur une période de la raie : `sky_peak_rad = amplitude`, `sky_rms_rad = amplitude / √2`.

### 6.3 `full_step_error` — l'erreur au pas complet, selon le courant et la température

| Champ de `value` | Type, unité | Sens |
|---|---|---|
| `points` | liste non vide d'objets | les configurations de courant mesurées |
| `points[].current` | `V` de la variable `current` (§ 5.5) | le courant de la mesure |
| `points[].harmonics` | liste non vide de raies : `k`, `amplitude_rad`, `phase_rad`, `phase_origin`, comme au § 6.2 | les raies du moteur, au pas complet (k = `steps_per_turn`) et à la période électrique (k = `steps_per_turn / 4`), et leurs harmoniques |

**La température** : un point porte la température de sa mesure dans la dépendance `temperature` du terme (§ 5.5), en
`range` ; une variation avec elle, quand la mesure en établira une, s'ajoutera en mineure.

**Effet**, au point dont le courant est celui de la carte à la fin des enregistrements : `sky_peak_rad` = la somme des
amplitudes, `sky_rms_rad` = √(Σ A² / 2).

**Le statut le plus attendu est `reported`, `not_compensable`** [D] : « les raies rapides de Berserker […] sont des
défauts du moteur et du driver : elles s'attaquent à la source, par le réglage du courant et du chopper, et la fiche dit
ce qui en reste » (architecture fonctionnelle § 3.7). Le réglage proposé cite le terme (§ 8) ; une fois le réglage
validé et le terme remesuré, il devient `compensated` par `board`.

### 6.4 `stiffness` — la raideur et sa non-linéarité

| Champ de `value` | Type, unité | Sens |
|---|---|---|
| `positive`, `negative` | objets | par sens du couple sur l'axe (le ressort par sens, synthèse extérieure § 6.3) |
| `….soft_n_m_per_rad` | Mesure, N·m/rad | la raideur dans la zone molle, autour du couple nul |
| `….hard_n_m_per_rad` | Mesure, N·m/rad | la raideur dans la zone dure |
| `….hard_threshold_n_m` | Mesure, N·m | τ_dur, le couple où la zone dure commence (architecture cible § 3.3) |

`attachment` dit l'étage du ressort mou : « c'est la **position** du ressort mou dans la chaîne qui compte »
(architecture cible § 3.1, point 2). Quand deux étages ont des signatures voisines, la mesure ne tranche pas toujours :
`{"state": "unattached"}` (architecture cible § 3.1, « Ce que la mesure ne tranche pas toujours »).

**Sans étalon de couple**, la raideur ne se donne pas en N·m/rad : « des masses connues […] servent d'étalon de couple,
puisque le courant ne se lit pas sur le TMC2660 » (architecture cible § 3.3). Elle est alors `not_identifiable`, ou
`not_measured`, avec `needs` le protocole des masses connues.

**Effet** : l'écart que la zone molle cause sur une pose, dans les conditions de couple des enregistrements ; le calcul
est celui de la caractérisation (§ 13).

### 6.5 `backlash` — le jeu et l'hystérésis

| Champ de `value` | Type, unité | Sens |
|---|---|---|
| `lost_motion_rad` | Mesure, rad d'axe | la perte de mouvement à l'inversion, mécanique : ce que l'axe perd avant que la sortie suive |
| `hysteresis_rad` | Mesure, rad d'axe | la largeur de l'hystérésis |
| `signature` | `"dead_zone"`, `"soft_hardening"`, `"elastic"` (ouverte) | la signature à l'inversion : zone morte (vis sans fin, engrenage), zone molle qui durcit avec hystérésis (harmonique), élastique linéaire (courroie) (architecture cible § 3.1, point 3) |

**Effet** : l'écart d'une inversion au cours d'une pose, sans rattrapage ; `remaining` le dit avec le rattrapage de la
carte ou la prescription qui garde l'axe d'un côté.

### 6.6 `resonance`

| Champ de `value` | Type, unité | Sens |
|---|---|---|
| `frequency_hz` | Mesure, Hz | la fréquence propre |
| `damping_ratio` | Mesure, sans unité | l'amortissement réduit |

**Effet** : l'amplitude sur le ciel de l'oscillation que montrent les enregistrements. Sans accéléromètre, le terme est
le plus souvent `not_measured` (architecture cible § 4 : l'accéléromètre voit « les vibrations, la résonance,
l'amortissement »).

### 6.7 `geometric_residual` — le résidu géométrique selon la position des axes

« Indexer le résidu sur les axes et non sur le ciel : une flexion est fonction de la posture de la mécanique ; la carte
survit aux nuits et aux cibles » (synthèse extérieure § 6.3). Un terme par axe : sa composante du résidu, sur la posture
des deux axes.

| Champ de `value` | Type, unité | Sens |
|---|---|---|
| `pier_side` | `"east"`, `"west"` en `eq` ; `"none"` en `altaz` | le côté du méridien de la carte |
| `axis1_nodes_rad`, `axis2_nodes_rad` | listes strictement croissantes, au moins deux nombres, rad | les nœuds de la grille, en angle d'axe de la carte [I : `pos` converti par les pas par tour d'axe, à l'origine de la maison de la carte ; une erreur de quelques minutes d'arc sur la posture ne change pas une flexion] |
| `residual_rad` | tableau de Mesure, rad, `residual_rad[i][j]` au nœud (`axis1_nodes_rad[i]`, `axis2_nodes_rad[j]`) | la composante du résidu sur cet axe : l'angle à ajouter à la position de la carte pour avoir celle du tube |

**Comment on la lit** [I : sans quoi deux lecteurs interpoleraient chacun à sa façon] : par interpolation bilinéaire
entre les nœuds ; hors du rectangle des nœuds, ou d'un autre côté du méridien, le terme est hors domaine, et rien ne
s'extrapole (§ 5.5).

**Effet**, contre le budget du pointage : `sky_peak_rad` = le plus grand |résidu| aux nœuds ; `sky_rms_rad` = sa moyenne
quadratique sur les nœuds.

**Ce qui se ressemble** : « la flexion, la gravité, la réfraction et l'erreur de mise en station » (architecture cible
§ 3.2). Une composante que le balayage ne sépare pas de la mise en station est `not_identifiable`, `confounded_with`
`polar_alignment`, et `needs` dit ce qui manque (l'autre côté du méridien, par exemple).

## 7. Les prescriptions

« Des actions mécaniques de l'utilisateur. […] Chaque prescription dit son coût : couple consommé, marge au goto,
usure » (architecture cible § 3.3) ; elles « sont émises par Cyclops, pas inventées par l'agent » (`scratchpad.md`
2026-10-23 00:14, [A]). Le courant de suivi et le chopper, que l'architecture cible § 3.3 rangeait parmi les
prescriptions, sont des réglages de la carte depuis la séparation dure [H 2026-10-23, architecture fonctionnelle § 3.5] :
ils sont au § 8.

| Champ | Type, unité | Sens | Lu par |
|---|---|---|---|
| `id` | chaîne | son identité stable | V R C |
| `axis` | `"axis1"`, `"axis2"`, ou absent pour la monture entière | l'axe qu'elle vise | R C |
| `action` | objet à discriminant `kind` (ouverte) | l'action, en SI : `{"kind": "imbalance_mass", "mass_kg", "arm_m", "torque_sign": 1 \| -1}` (une masse, son bras, et le sens du couple qu'elle pose sur l'axe, dans le sens positif de l'axe ou contre lui) ; `{"kind": "belt_tension", "tension_n"}` | R C |
| `cost.torque` | `{"state": "computed", "n_m": …}` ou `{"state": "not_computed"}` | le couple consommé | R |
| `cost.goto_margin` | `{"state": "measured", "fraction": …}` ou `{"state": "not_measured"}` | la part de la marge au goto qu'elle consomme | R |
| `cost.wear` | `{"state": "assessed", "level": "low" \| "moderate" \| "high"}` ou `{"state": "not_assessed"}` | l'usure | R |
| `justification.terms` | liste non vide d'`id` de termes | les termes qu'elle compense ou compenserait | V R C |
| `state.state` | `"proposed"`, `"applied"`, `"declined"` (fermée) | proposée ; appliquée (l'utilisateur l'a dit, et l'enregistrement le porte) ; refusée par l'utilisateur | R C |
| `state.history` | liste non vide de `{"state", "at"}`, la dernière égale à `state.state` | quand chaque état a été établi : `at` vaut `{"kind": "this_version"}`, `{"kind": "version", "sha256"}` ou `{"kind": "recording", "recording": <id>}` | R C |

**Le sens de la masse est un signe, pas une phrase** [I] : « côté est », « côté du tube » sont au rendu ; la fiche dit
le sens du couple sur l'axe, que le rendu traduit selon `role` et `mount.family`.

## 8. Les réglages proposés pour la carte

« La caractérisation **propose** une valeur, avec la mesure qui la justifie ; la liaison **applique** et **relit**, par
une opération nommée, sous ses gardes ; l'utilisateur **valide**. » « Volatile pendant l'essai, en EEPROM à la
validation » ; quand la carte n'offre pas de volatile, « l'ancienne valeur est journalisée et restaurable : aujourd'hui,
seul le chopper (0008) en a un » [H 2026-10-23, architecture fonctionnelle § 3.6 ; `scratchpad.md` 19:42 : « valider
l'écriture EEPROM, c'est l'utilisateur »].

| Champ | Type, unité | Sens | Lu par |
|---|---|---|---|
| `id` | chaîne | son identité stable | V R C |
| `axis` | `"axis1"`, `"axis2"`, ou absent pour la carte entière | l'axe | R C |
| `kind` | `"reduction"`, `"steps_per_turn"`, `"current"`, `"chopper"`, `"microsteps"`, `"backlash"`, `"reversed"`, `"sidereal_clock"`, `"phase_table"` (ouverte) | ce qui se règle (architecture fonctionnelle § 3.6, « Ce qu'on règle ») | R C |
| `board_value` | la forme de la variable de configuration du même nom (§ 5.5) ; pour `backlash`, celle de `backlash_setting` ; pour `sidereal_clock`, à fixer quand l'écriture fine sera livrée (architecture fonctionnelle § 11) | la valeur proposée, **dans les unités de la carte** | R C |
| `previous` | même forme | la valeur lue avant ; toujours présente : « l'ancienne valeur est journalisée et restaurable » (spec, les gardes) | R C |
| `volatile` | booléen | la carte offre-t-elle une écriture volatile pour ce réglage | R C |
| `justification.terms` | liste non vide d'`id` de termes | les termes qui le justifient | V R C |
| `justification.evidence` | `{"kind": "measured", "measured_rad" ou autre Mesure en SI, "resolution_…": <pas du format de la carte, en SI>}` ou `{"kind": "compared", "candidates": [{"board_value", "sky_rms_rad": Mesure}, …]}` | la mesure qui le justifie : une grandeur mesurée et le pas du format qui l'écrit (« seulement ce que la mesure établit (hors de son incertitude, au-dessus de la résolution du format) », architecture fonctionnelle § 3.6, les gardes de la spec) ; ou des configurations essayées, comparées sur leur effet | R C |
| `state.state` | `"proposed"`, `"tried"`, `"validated"`, `"refused"` (fermée) | son état : proposé ; essayé (appliqué et relu par la liaison) ; validé (l'utilisateur a accepté qu'il devienne durable) ; refusé | R C |
| `state.history` | comme au § 7 | quand chaque état a été établi | R C |
| `state.previous_restored` | sous `refused` seulement, et alors obligatoire : `{"state": "read_back", "at": …}` ou `{"state": "not_read_back"}` | la valeur d'avant relue après un refus, pour un réglage que l'essai a écrit en EEPROM | R C |

**La valeur d'un réglage reste dans les unités de la carte, et c'est voulu** [I] : c'est l'entier que l'opération
écrira et que la liaison relira ; une conversion en SI arrondirait, et la relecture ne se comparerait plus. La mesure qui
le justifie, elle, est en SI.

**L'état que porte une version est celui que ses enregistrements établissent** [D, de la décision 2] : une version ne
change plus, et elle est la fonction de ses enregistrements. Un essai, une validation, un refus arrivent entre deux
passes ; ils sont publiés par la caractérisation sur son interface (architecture fonctionnelle § 5, « la caractérisation
→ tous (sa progression, ses propositions) », à écrire), enregistrés, et la passe suivante les porte dans la fiche. Le
lecteur qui veut l'état vivant d'un réglage (l'interface) le lit là, pas dans la fiche.

**Une valeur réglée change l'empreinte** (architecture fonctionnelle § 3.6) : elle change la variable du § 5.5, et les
termes qui en dépendent sortent de leur domaine jusqu'à la passe suivante.

**Le modèle de pointage n'est pas un réglage de la fiche** : voir les Écarts (§ 14).

**Une version porte** chaque réglage et chaque prescription qu'un de ses termes cite, et ceux qui ne sont pas dans un état
final (`validated`, `refused` ; `applied`, `declined`) ; les autres peuvent ne plus y être, et restent dans la lignée
[I].

## 9. Les lecteurs

La même fiche, lue par chacun pour ce qu'il en fait. « Hors domaine » est le jugement du § 5.5.

| Lecteur | Ce qu'il lit | Un terme `not_measured` | Un terme `not_identifiable` | Un terme hors de son domaine |
|---|---|---|---|---|
| **La boucle** (architecture fonctionnelle § 3.7) | `axes` (les rôles, la chaîne) ; les termes `line` et `full_step_error` compensés par `cyclops` (`k`, `amplitude_rad`, `phase_rad`, `phase_origin`) pour l'anticipation ; `ratio` ; `stiffness` et `resonance` pour les bornes de sa loi ; `backlash` ; la `validity` de chacun ; la variable de configuration courante, de sa source | aucune anticipation, aucune borne tirée de lui : la contre-réaction le prend, avec ses bornes à elle, que son contrat dira | idem | **l'anticipation de ce terme perd son poids, et la contre-réaction reprend la main** (architecture fonctionnelle § 3.7). Une phase `session` d'un autre enregistrement est tenue pour inconnue (§ 6.2) : k et l'amplitude amorcent son filtre, la phase se retrouve en ligne |
| **Le pointage** (§ 3.8) | `geometric_residual`, compensé par `cyclops`, et sa `validity` ; `mount`, `axes.*.role` — quand il entrera : « pas avant que T s'écrive » (spec, § OPM ; architecture fonctionnelle § 3.8) | aucune correction : la position de la carte seule | idem | aucune correction : hors de la région couverte, d'un autre côté du méridien, ou une variable changée (l'optique, la caméra, le chercheur, la charge) ; jamais d'extrapolation |
| **La veille** (§ 3.9) | tous les termes mesurés, leur `sigma` (le NIS dans son intervalle), leur `validity` ; `expected_k` et les raies attendues ; `lineage.parent` ; les innovations de la boucle | rien à vérifier ; rien n'en fait dire « la monture a changé » | idem | il n'est pas jugé sur ses innovations ; elle publie qu'il est hors domaine, et quelle variable l'en a sorti, pas « la monture a changé ». Elle peut appeler la caractérisation passive ; une alarme ne change jamais le mode (architecture fonctionnelle § 3.9) |
| **Le rendu** (§ 3.12) | tout | « non mesuré », avec `needs` ; **jamais zéro, jamais omis** | « non identifiable », avec `confounded_with` et `needs` ; jamais zéro | le terme, sa valeur, et « hors de son domaine », avec la variable, sa valeur à la mesure et sa valeur courante ; une dépendance `unknown` à la mesure est « non vérifiée ». Le verdict, l'effet en pixels et les prescriptions sont recopiés, jamais recalculés [H 2026-10-23, architecture cible § 7] |
| **La caractérisation** (la version parente) | tout : les valeurs comme a priori, la chaîne, les `id` à garder, les réglages et les prescriptions et leurs états | aucun a priori ; `needs` lui dit quel protocole proposer | aucun a priori ; `needs` lui dit ce qui manquait | sa valeur n'est pas un a priori : le terme se réidentifie dans la configuration nouvelle |

**Sans fiche** (aucune, ou refusée, § 10.4 et § 11) : chacun fait comme si chaque terme était `not_measured`. C'est le
niveau 1 de la dégradation, « TeenAstro seul, réglé » (architecture fonctionnelle § 7) ; la boucle, si elle tourne, n'a
que sa contre-réaction.

**Une version nouvelle** [I] : un lecteur relit la version courante à son démarrage, et quand la caractérisation annonce
une version nouvelle (son interface, à écrire). La boucle la prend par son mode ombre : « un apprentissage nouveau tourne
sans être appliqué, et ne s'active que quand il bat la contre-réaction seule » (architecture fonctionnelle § 3.7).

[à écrire `out_of_domain_the_loop_gives_the_term_no_weight`, au contrat de la boucle] [test
`a_session_phase_from_another_recording_is_not_applied`]

## 10. Les versions

### 10.1 La lignée

**Une version de fiche par passe de caractérisation, immuable** ; chaque version nomme sa version parente, les
enregistrements dont elle est la fonction et la version de l'algorithme qui l'a produite ; pas de version par terme
[décision 2]. La première a `parent` `none`. Une passe ordinaire part de la version courante ; une **réanalyse**
(l'algorithme s'est amélioré, ou le budget a changé) repart de la parente de la version qu'elle refait, sur les mêmes
enregistrements : la lignée est un arbre, et la version courante est celle que désigne le pointeur (§ 11).

### 10.2 L'immuabilité

Un fichier de version ne se réécrit jamais, ne se complète jamais, et ne se supprime pas par la caractérisation au cours
d'une passe. Une correction est une version nouvelle. Ce qui change entre deux passes (l'état d'un réglage, d'une
prescription, une variable) n'entre dans la fiche que par la passe suivante (§ 8).

### 10.3 La reproductibilité

« La même entrée donne la même fiche : c'est ce qui permet de réanalyser une séance quand l'algorithme s'améliore »
[décision 2] ; la caractérisation est « une fonction pure d'un enregistrement » (architecture fonctionnelle § 3.5, d'après l'architecture
cible § 5, [A 2026-10-23]).

- **L'entrée est toute dans `lineage`** : la version parente (ses octets, désignés par leur somme), les enregistrements
  (par leurs sommes), la déclaration, les deux budgets, l'échelle de la caméra, et la version de l'algorithme. Rien
  d'autre ne peut changer la fiche : ni l'horloge, ni le hasard, ni l'état du répertoire [I]. Ce qu'un enregistrement
  porte, comment une passe le désigne et ce que valent ses trous : `7_Docs/contrat-enregistrement.md`.
  *Remplace « ni l'état du répertoire [I]. » : renvoi au contrat de l'enregistrement (#353).*
- **Les octets sont déterministes** [I] : les clés dans l'ordre des tables de ce contrat ; `terms`, `prescriptions`,
  `settings` triés par `id`, `lineage.recordings` par `name` ; les nombres dans leur forme la plus courte qui se relit
  exactement ; un seul encodage (UTF-8, sans BOM). La même entrée donne donc les mêmes octets, la même somme, le même
  fichier : **refaire une passe identique ne crée rien** (§ 11).
- **Sur une même plateforme.** D'une plateforme à l'autre, les fonctions mathématiques de la bibliothèque C peuvent
  différer à leur dernier bit (`4_Firmware/pec/README.md`, « What it does, and does not » ; la base de tetra3 générée ailleurs a donné
  d'autres octets, `CLAUDE.md`, § Gotchas) : la preuve de reproductibilité se fait sur la plateforme qui a écrit la
  version [D].

[test `the_same_inputs_give_the_same_bytes`, `a_reanalysis_of_the_same_inputs_creates_no_new_version`]

### 10.4 La version du format, et un lecteur qui ne la connaît pas

`format_version` vaut `"<majeure>.<mineure>"`, `"1.0"` pour ce contrat. **La règle** est celle du protocole de la
socket (`7_Docs/contrat-socket-liaison.md` § 10.7, [décision de l'architecte, 2026-10-19]) : un ajout fait une version
mineure, un retrait ou un changement de sens une majeure. Pour la fiche [I] :
- **mineure** : un champ, une sorte de terme, une variable de configuration, une valeur d'une liste *ouverte* (§ 2,
  règle 6) ;
- **majeure** : un retrait, un changement de sens ou d'unité, une valeur nouvelle dans une liste *fermée* (le statut,
  `by`, `why`, `domain`, la forme de `at_measure`, `origin`, l'état d'un réglage ou d'une prescription, l'origine d'une
  phase).

**La conduite écrite d'un lecteur** :
1. `format` n'est pas `"cyclops-fiche"`, ou la **majeure** n'est pas la sienne : il **refuse la fiche entière**, fait
   comme sans fiche (§ 9) et publie le motif (`fiche_incompatible`, § 11). Il ne lit pas « ce qu'il reconnaît » : un sens
   a pu changer [test `an_unknown_major_is_refused_and_the_reader_runs_without_fiche`].
2. Même majeure, **mineure plus récente** que la sienne : il lit, et **ignore les champs qu'il ne connaît pas** ; un
   terme d'une **sorte inconnue** est ignoré par la boucle, le pointage et la veille (aucune anticipation, aucune
   correction n'en vient), et le rendu le montre « terme d'un format plus récent, non lu » ; une **variable inconnue**
   dans `depends_on` met le terme hors domaine (§ 5.5) ; une valeur inconnue d'une liste ouverte (un `needs`, une
   `action`, un `effect`) est montrée telle par le rendu [test `a_later_minor_is_read_its_unknown_fields_ignored`].
3. Même majeure, **mineure plus ancienne** : il lit. Une sorte que cette mineure ne connaissait pas est, pour lui,
   `not_measured` sur chaque axe : elle ne faisait pas partie du catalogue, elle n'est pas nulle (§ 2, règle 1).
4. **Une fiche qui viole une règle du § 2** (une clé interdite sous un statut, un `null`, une référence qui ne se résout
   pas, une sorte absente d'un axe) est refusée entière, motif `fiche_invalid` : il n'y a qu'un écrivain, et une
   violation est un défaut de lui, pas une donnée.

## 11. La conservation

**Où** [I]. Sous un répertoire durable, `--fiche-dir`, par défaut `/var/lib/cyclops/fiche/` : les images tiennent leur
état durable sous `/var/lib/<image>/`, sur la seconde partition de la carte, en ext4 (`4_Firmware/image/README.md:486`,
`1164`). Jamais sous `/run` ni dans un `tmpfs` : une fiche survit au redémarrage.

```
/var/lib/cyclops/fiche/<mount.id>/
    versions/<sha256>.json     une version : ses octets, nommés par leur somme SHA-256
    current.json               le pointeur vers la version courante
```

- **Le nom d'une version est la somme de ses octets** : le fichier ne la contient pas (§ 3), son nom la porte, et la
  `parent` d'une version fille la cite.
- **Le pointeur** : `{"format": "cyclops-fiche-current", "format_version": "1.0", "sha256": <64 hexadécimaux>}`.

**L'écriture, par le seul écrivain**, atomique comme les autres contrats l'exigent (fichier temporaire, `fsync`,
renommage : Q5, `7_Docs/contrat-socket-liaison.md` l. 371 ; la fonction `write_atomic` de la liaison le fait,
`4_Firmware/liaison/src/time.rs:146-161`) :
1. sérialiser la version (§ 10.3), la relire et la vérifier contre les règles du § 2 : l'écrivain ne publie jamais ce
   qu'un lecteur refuserait [I] ;
2. calculer sa somme ; **si `versions/<sha256>.json` existe déjà, la passe n'a rien produit de nouveau** : aller à 5 ;
3. écrire `versions/.<sha256>.json.tmp` dans le même répertoire, `fsync` du fichier, renommer en `<sha256>.json` ;
4. **`fsync` du répertoire `versions/`, et son échec arrête la passe** [I] : la liaison ignore cet échec
   (`time.rs:157-159`), mais ici le pointeur ne doit jamais désigner une version dont le nom n'est pas durable ;
5. écrire le pointeur de même (`.current.json.tmp`, `fsync`, renommage, `fsync` du répertoire de la monture), s'il doit
   désigner cette version.

**Une coupure** à n'importe quel octet laisse le pointeur ancien ou nouveau, jamais à moitié ; au pire une version
complète que rien ne désigne encore, ou un `.tmp` que la passe suivante supprime [test
`a_power_cut_never_leaves_a_half_written_version`].

**Comment un lecteur trouve la version courante** : il lit `current.json`, ouvre `versions/<sha256>.json`, calcule la
somme de ses octets et la compare au nom ; puis il lit le format (§ 10.4) et les règles (§ 2). Le motif d'un échec,
publié par ce lecteur [I, des noms à ajouter à la table unique des motifs, `4_Firmware/messages/`, quand un lecteur les
publiera] : `fiche_absent` (pas de pointeur : aucune fiche pour cette monture), `fiche_corrupt` (la somme ne correspond
pas, ou le JSON ne se lit pas), `fiche_incompatible`, `fiche_invalid`. Dans tous les cas, il fait comme sans fiche (§ 9).
Il ne lit jamais une version que ne désigne pas le pointeur, sauf la caractérisation pour une réanalyse.

## 12. L'exemple

Une fiche plausible pour une monture de validation de l'architecture cible § 3.1, « la vis sans fin de l'EQ6, une bonne
vérité classique ». Les chiffres sont inventés, à des ordres de grandeur vraisemblables ; les sommes SHA-256 sont
fictives. La monture : une EQ dont chaque axe est une courroie 12 → 48 dents puis une vis sans fin 1:180, soit 720 tours
moteur par tour d'axe et une vis qui tourne en 478,7 s au sidéral ; moteurs de 200 pas au 1/256 ; driver TMC2660 sur une
carte 260. Deux nuits enregistrées : `r1` (balayage du ciel, inversions, masses connues, gotos ; l'utilisateur y a posé
le lest prescrit par la version parente, et validé le jeu de l'axe 2), `r2` (des tours à vitesse donnée sur l'axe 1, à
deux courants, sans heure établie). Budget de la tenue 0,5″ RMS sur une pose de 300 s, du pointage 10″ ; caméra de
l'utilisateur à 1,2″ par pixel.

Ce qu'il montre : les cinq statuts (`compensated` par `cyclops`, par `board` et par `prescription` ; `prescribed` ;
`reported`, pour les deux motifs ; `not_identifiable` ; `not_measured`), une prescription proposée et une appliquée, un
réglage proposé (le courant de l'axe 1) et un validé (le jeu de l'axe 2) ; un reste mesuré et un reste non mesuré ; des
dépendances `equals`, `one_of` et `unknown` ; les sept sortes sur chaque axe, et les quatre raies que la chaîne attend
sur l'axe 2, non mesurées faute de tours sur cet axe.

Il est mis en forme pour être lu ; les octets d'une vraie version sont ceux du § 10.3.

```json
{
  "format": "cyclops-fiche",
  "format_version": "1.0",
  "mount": {"id": "eq6-validation", "family": "eq"},
  "lineage": {
    "parent": {"state": "version", "sha256": "4be1c07a9d3f5e2b8c6a0f1e7d9b3c5a2e4f6081a3c5e7f9b1d3f5a7c9e1b3d5"},
    "algorithm": {"software": "cyclops-characterisation", "version": "0.1.0"},
    "recordings": [
      {"id": "r1", "name": "session-00000042-000001.cyrec", "bytes": 734003200,
       "sha256": "0d6f2a4c8e1b3d5f7a9c2e4b6d8f0a1c3e5b7d9f2a4c6e8b0d2f4a6c8e1b3d5f",
       "utc": {"state": "established", "first": "2026-11-02T19:41:07Z", "last": "2026-11-02T23:58:40Z"}},
      {"id": "r2", "name": "session-00000043-000001.cyrec", "bytes": 512753664,
       "sha256": "7a1c3e5b9d2f4a6c8e0b2d4f6a8c1e3b5d7f9a2c4e6b8d0f2a4c6e8b1d3f5a7c",
       "utc": {"state": "not_established"}}
    ],
    "declaration": {"state": "declared", "sha256": "c3e5a7b9d1f3a5c7e9b2d4f6a8c0e1b3d5f7a9c2e4b6d8f0a2c4e6b8d1f3a5c7"},
    "budget": {"holding": {"state": "given", "rms_rad": 2.424068e-6, "exposure_s": 300},
               "pointing": {"state": "given", "peak_rad": 4.848137e-5}},
    "imaging": {"state": "given", "scale_rad_per_px": 5.817764e-6}
  },
  "axes": {
    "axis1": {
      "role": "ra",
      "chain": {
        "origin": "declared_verified",
        "stages": [
          {"id": "s1", "type": "belt", "ratio": {"state": "declared", "value": 4}, "teeth": {"input": 12, "output": 48}},
          {"id": "s2", "type": "worm", "ratio": {"state": "declared", "value": 180}}
        ]
      }
    },
    "axis2": {
      "role": "dec",
      "chain": {
        "origin": "declared",
        "stages": [
          {"id": "s1", "type": "belt", "ratio": {"state": "declared", "value": 4}, "teeth": {"input": 12, "output": 48}},
          {"id": "s2", "type": "worm", "ratio": {"state": "declared", "value": 180}}
        ]
      }
    }
  },
  "terms": [
    {"id": "axis1.backlash", "axis": "axis1", "kind": "backlash", "domain": "scalar",
     "attachment": {"state": "attached", "stage": "s2"},
     "status": {"state": "compensated", "by": "prescription", "prescription": "p-axis1-imbalance"},
     "value": {"lost_motion_rad": {"est": 1.066590e-4, "sigma": 7.272205e-6},
               "hysteresis_rad": {"est": 4.848137e-6, "sigma": 2.424068e-6},
               "signature": "dead_zone"},
     "effect": {"sky_peak_rad": 1.066590e-4, "sky_rms_rad": 3.0e-5,
                "pixels": {"state": "computed", "peak": 18.333},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "remaining": {"state": "measured", "sky_peak_rad": 9.7e-7, "sky_rms_rad": 3.9e-7,
                   "pixels": {"state": "computed", "peak": 0.167},
                   "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r1"], "protocol": "reversals",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "backlash_setting", "axis": "axis1", "at_measure": {"state": "known", "equals": {"arcsec": 0, "rate": 32}}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}},
       {"variable": "reversed", "axis": "axis1", "at_measure": {"state": "known", "equals": false}}
     ]}},

    {"id": "axis1.full_step", "axis": "axis1", "kind": "full_step_error", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "motor"},
     "status": {"state": "reported", "why": "not_compensable"},
     "value": {"points": [
       {"current": {"low_ma": 600, "high_ma": 1200},
        "harmonics": [
          {"k": {"est": 50.0, "sigma": 0.002}, "amplitude_rad": {"est": 1.939255e-6, "sigma": 3.878509e-7},
           "phase_rad": {"est": 0.84, "sigma": 0.21}, "phase_origin": {"state": "session", "recording": "r2"}},
          {"k": {"est": 200.0, "sigma": 0.008}, "amplitude_rad": {"est": 4.363323e-6, "sigma": 3.878509e-7},
           "phase_rad": {"est": -1.37, "sigma": 0.09}, "phase_origin": {"state": "session", "recording": "r2"}}
        ]},
       {"current": {"low_ma": 600, "high_ma": 1500},
        "harmonics": [
          {"k": {"est": 50.0, "sigma": 0.002}, "amplitude_rad": {"est": 9.696274e-7, "sigma": 3.878509e-7},
           "phase_rad": {"est": 0.91, "sigma": 0.40}, "phase_origin": {"state": "session", "recording": "r2"}},
          {"k": {"est": 200.0, "sigma": 0.008}, "amplitude_rad": {"est": 1.696848e-6, "sigma": 3.878509e-7},
           "phase_rad": {"est": -1.29, "sigma": 0.23}, "phase_origin": {"state": "session", "recording": "r2"}}
        ]}
     ]},
     "effect": {"sky_peak_rad": 6.302578e-6, "sky_rms_rad": 3.376337e-6,
                "pixels": {"state": "computed", "peak": 1.083},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "provenance": {"recordings": ["r2"], "protocol": "turns_at_rate",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "current", "axis": "axis1", "at_measure": {"state": "known", "one_of": [{"low_ma": 600, "high_ma": 1200}, {"low_ma": 600, "high_ma": 1500}]}},
       {"variable": "microsteps", "axis": "axis1", "at_measure": {"state": "known", "equals": 8}},
       {"variable": "steps_per_turn", "axis": "axis1", "at_measure": {"state": "known", "equals": 200}},
       {"variable": "silent", "axis": "axis1", "at_measure": {"state": "known", "equals": false}},
       {"variable": "chopper", "axis": "axis1", "at_measure": {"state": "unknown"}},
       {"variable": "phase_table", "axis": "axis1", "at_measure": {"state": "known", "equals": "none"}},
       {"variable": "driver", "at_measure": {"state": "known", "equals": {"axis_driver": 4, "board": 260}}},
       {"variable": "temperature", "at_measure": {"state": "unknown"}}
     ]}},

    {"id": "axis1.geometric_residual", "axis": "axis1", "kind": "geometric_residual", "domain": "axis_position",
     "status": {"state": "compensated", "by": "cyclops"},
     "value": {"pier_side": "east",
               "axis1_nodes_rad": [-1.0, 0.0, 1.0],
               "axis2_nodes_rad": [0.3, 0.9],
               "residual_rad": [
                 [{"est": 5.817764e-5, "sigma": 7.272205e-6}, {"est": 8.969053e-5, "sigma": 7.272205e-6}],
                 [{"est": 9.696274e-6, "sigma": 7.272205e-6}, {"est": 2.908882e-5, "sigma": 7.272205e-6}],
                 [{"est": -4.363323e-5, "sigma": 7.272205e-6}, {"est": -1.212034e-4, "sigma": 7.272205e-6}]
               ]},
     "effect": {"sky_peak_rad": 1.212034e-4, "sky_rms_rad": 6.947822e-5,
                "pixels": {"state": "computed", "peak": 20.833},
                "verdict": {"state": "judged", "budget": "pointing", "result": "above"}},
     "remaining": {"state": "not_measured"},
     "provenance": {"recordings": ["r1"], "protocol": "sky_scan",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "optics", "at_measure": {"state": "known", "equals": "tube-150-750"}},
       {"variable": "camera", "at_measure": {"state": "known", "equals": "asi533"}},
       {"variable": "finder", "at_measure": {"state": "known", "equals": "imx296-16mm"}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}},
       {"variable": "temperature", "at_measure": {"state": "unknown"}}
     ]}},

    {"id": "axis1.line.belt-tooth", "axis": "axis1", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s1", "part": "meshing", "harmonic": 1, "expected_k": 12.0},
     "status": {"state": "reported", "why": "below_budget"},
     "value": {"k": {"est": 12.0, "sigma": 0.001}, "amplitude_rad": {"est": 1.454441e-6, "sigma": 2.424068e-7},
               "phase_rad": {"est": 0.30, "sigma": 0.17}, "phase_origin": {"state": "session", "recording": "r2"}},
     "effect": {"sky_peak_rad": 1.454441e-6, "sky_rms_rad": 1.028445e-6,
                "pixels": {"state": "computed", "peak": 0.25},
                "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r2"], "protocol": "turns_at_rate",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "reversed", "axis": "axis1", "at_measure": {"state": "known", "equals": false}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}}
     ]}},

    {"id": "axis1.line.pulley-1", "axis": "axis1", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s1", "part": "input_shaft", "harmonic": 1, "expected_k": 1.0},
     "status": {"state": "compensated", "by": "cyclops"},
     "value": {"k": {"est": 1.0, "sigma": 8.0e-5}, "amplitude_rad": {"est": 3.878509e-6, "sigma": 2.424068e-7},
               "phase_rad": {"est": 2.71, "sigma": 0.06}, "phase_origin": {"state": "session", "recording": "r2"}},
     "effect": {"sky_peak_rad": 3.878509e-6, "sky_rms_rad": 2.742520e-6,
                "pixels": {"state": "computed", "peak": 0.667},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "remaining": {"state": "not_measured"},
     "provenance": {"recordings": ["r2"], "protocol": "turns_at_rate",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "reversed", "axis": "axis1", "at_measure": {"state": "known", "equals": false}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}}
     ]}},

    {"id": "axis1.line.worm-1", "axis": "axis1", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s2", "part": "input_shaft", "harmonic": 1, "expected_k": 0.25},
     "status": {"state": "compensated", "by": "cyclops"},
     "value": {"k": {"est": 0.25, "sigma": 2.0e-5}, "amplitude_rad": {"est": 7.272205e-5, "sigma": 2.424068e-7},
               "phase_rad": {"est": 1.12, "sigma": 0.02}, "phase_origin": {"state": "session", "recording": "r2"}},
     "effect": {"sky_peak_rad": 7.272205e-5, "sky_rms_rad": 5.142226e-5,
                "pixels": {"state": "computed", "peak": 12.5},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "remaining": {"state": "measured", "sky_peak_rad": 2.908882e-6, "sky_rms_rad": 2.056897e-6,
                   "pixels": {"state": "computed", "peak": 0.5},
                   "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r1", "r2"], "protocol": "turns_at_rate",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "reversed", "axis": "axis1", "at_measure": {"state": "known", "equals": false}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}}
     ]}},

    {"id": "axis1.line.worm-2", "axis": "axis1", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s2", "part": "input_shaft", "harmonic": 2, "expected_k": 0.5},
     "status": {"state": "compensated", "by": "cyclops"},
     "value": {"k": {"est": 0.5, "sigma": 4.0e-5}, "amplitude_rad": {"est": 1.454441e-5, "sigma": 2.424068e-7},
               "phase_rad": {"est": -0.41, "sigma": 0.03}, "phase_origin": {"state": "session", "recording": "r2"}},
     "effect": {"sky_peak_rad": 1.454441e-5, "sky_rms_rad": 1.028445e-5,
                "pixels": {"state": "computed", "peak": 2.5},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "remaining": {"state": "not_measured"},
     "provenance": {"recordings": ["r1", "r2"], "protocol": "turns_at_rate",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "reversed", "axis": "axis1", "at_measure": {"state": "known", "equals": false}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}}
     ]}},

    {"id": "axis1.ratio", "axis": "axis1", "kind": "ratio", "domain": "scalar",
     "status": {"state": "reported", "why": "below_budget"},
     "value": {"motor_turns_per_axis_turn": {"est": 720.0004, "sigma": 0.0005}},
     "effect": {"sky_peak_rad": 1.215e-8, "sky_rms_rad": 7.017e-9,
                "pixels": {"state": "computed", "peak": 0.002},
                "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r1", "r2"], "protocol": "long_holding",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "reduction", "axis": "axis1", "at_measure": {"state": "known", "equals": 720000}},
       {"variable": "steps_per_turn", "axis": "axis1", "at_measure": {"state": "known", "equals": 200}}
     ]}},

    {"id": "axis1.resonance", "axis": "axis1", "kind": "resonance", "domain": "scalar",
     "status": {"state": "not_measured", "needs": [{"kind": "sensor", "sensor": "accelerometer"}]}},

    {"id": "axis1.stiffness", "axis": "axis1", "kind": "stiffness", "domain": "scalar",
     "attachment": {"state": "attached", "stage": "s1"},
     "status": {"state": "compensated", "by": "prescription", "prescription": "p-axis1-imbalance"},
     "value": {
       "positive": {"soft_n_m_per_rad": {"est": 3.0e4, "sigma": 0.5e4},
                    "hard_n_m_per_rad": {"est": 1.0e5, "sigma": 0.1e5},
                    "hard_threshold_n_m": {"est": 0.62, "sigma": 0.08}},
       "negative": {"soft_n_m_per_rad": {"est": 2.8e4, "sigma": 0.5e4},
                    "hard_n_m_per_rad": {"est": 0.95e5, "sigma": 0.1e5},
                    "hard_threshold_n_m": {"est": 0.58, "sigma": 0.08}}},
     "effect": {"sky_peak_rad": 2.0667e-5, "sky_rms_rad": 7.0e-6,
                "pixels": {"state": "computed", "peak": 3.552},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "remaining": {"state": "measured", "sky_peak_rad": 1.2e-6, "sky_rms_rad": 4.8e-7,
                   "pixels": {"state": "computed", "peak": 0.206},
                   "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r1"], "protocol": "known_masses",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}},
       {"variable": "temperature", "at_measure": {"state": "unknown"}}
     ]}},

    {"id": "axis2.backlash", "axis": "axis2", "kind": "backlash", "domain": "scalar",
     "attachment": {"state": "attached", "stage": "s2"},
     "status": {"state": "compensated", "by": "board", "setting": "set-axis2-backlash"},
     "value": {"lost_motion_rad": {"est": 1.822899e-4, "sigma": 5.817764e-6},
               "hysteresis_rad": {"est": 9.696274e-6, "sigma": 3.878509e-6},
               "signature": "dead_zone"},
     "effect": {"sky_peak_rad": 1.822899e-4, "sky_rms_rad": 1.289e-4,
                "pixels": {"state": "computed", "peak": 31.333},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "remaining": {"state": "measured", "sky_peak_rad": 7.272205e-6, "sky_rms_rad": 1.939255e-6,
                   "pixels": {"state": "computed", "peak": 1.25},
                   "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r1"], "protocol": "reversals",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "backlash_setting", "axis": "axis2", "at_measure": {"state": "known", "equals": {"arcsec": 38, "rate": 32}}},
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}},
       {"variable": "reversed", "axis": "axis2", "at_measure": {"state": "known", "equals": false}}
     ]}},

    {"id": "axis2.full_step", "axis": "axis2", "kind": "full_step_error", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "motor"},
     "status": {"state": "not_measured", "needs": [{"kind": "protocol", "protocol": "turns_at_rate"}]}},

    {"id": "axis2.geometric_residual", "axis": "axis2", "kind": "geometric_residual", "domain": "axis_position",
     "status": {"state": "not_identifiable",
                "confounded_with": [{"kind": "effect", "effect": "polar_alignment"}],
                "needs": [{"kind": "coverage", "pier_side": "west"}, {"kind": "protocol", "protocol": "sky_scan"}]},
     "provenance": {"recordings": ["r1"], "protocol": "sky_scan",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]}},

    {"id": "axis2.line.belt-tooth", "axis": "axis2", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s1", "part": "meshing", "harmonic": 1, "expected_k": 12.0},
     "status": {"state": "not_measured", "needs": [{"kind": "protocol", "protocol": "turns_at_rate"}]}},

    {"id": "axis2.line.pulley-1", "axis": "axis2", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s1", "part": "input_shaft", "harmonic": 1, "expected_k": 1.0},
     "status": {"state": "not_measured", "needs": [{"kind": "protocol", "protocol": "turns_at_rate"}]}},

    {"id": "axis2.line.worm-1", "axis": "axis2", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s2", "part": "input_shaft", "harmonic": 1, "expected_k": 0.25},
     "status": {"state": "not_measured", "needs": [{"kind": "protocol", "protocol": "turns_at_rate"}]}},

    {"id": "axis2.line.worm-2", "axis": "axis2", "kind": "line", "domain": "motor_angle",
     "attachment": {"state": "attached", "stage": "s2", "part": "input_shaft", "harmonic": 2, "expected_k": 0.5},
     "status": {"state": "not_measured", "needs": [{"kind": "protocol", "protocol": "turns_at_rate"}]}},

    {"id": "axis2.ratio", "axis": "axis2", "kind": "ratio", "domain": "scalar",
     "status": {"state": "reported", "why": "below_budget"},
     "value": {"motor_turns_per_axis_turn": {"est": 719.998, "sigma": 0.003}},
     "effect": {"sky_peak_rad": 6.077e-8, "sky_rms_rad": 3.509e-8,
                "pixels": {"state": "computed", "peak": 0.010},
                "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
     "provenance": {"recordings": ["r1"], "protocol": "gotos",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "reduction", "axis": "axis2", "at_measure": {"state": "known", "equals": 720000}},
       {"variable": "steps_per_turn", "axis": "axis2", "at_measure": {"state": "known", "equals": 200}}
     ]}},

    {"id": "axis2.resonance", "axis": "axis2", "kind": "resonance", "domain": "scalar",
     "status": {"state": "not_measured", "needs": [{"kind": "sensor", "sensor": "accelerometer"}]}},

    {"id": "axis2.stiffness", "axis": "axis2", "kind": "stiffness", "domain": "scalar",
     "attachment": {"state": "attached", "stage": "s1"},
     "status": {"state": "prescribed", "prescription": "p-axis2-imbalance"},
     "value": {
       "positive": {"soft_n_m_per_rad": {"est": 1.2e4, "sigma": 0.3e4},
                    "hard_n_m_per_rad": {"est": 8.0e4, "sigma": 1.5e4},
                    "hard_threshold_n_m": {"est": 0.25, "sigma": 0.05}},
       "negative": {"soft_n_m_per_rad": {"est": 1.3e4, "sigma": 0.3e4},
                    "hard_n_m_per_rad": {"est": 7.5e4, "sigma": 1.5e4},
                    "hard_threshold_n_m": {"est": 0.24, "sigma": 0.05}}},
     "effect": {"sky_peak_rad": 2.083333e-5, "sky_rms_rad": 6.0e-6,
                "pixels": {"state": "computed", "peak": 3.581},
                "verdict": {"state": "judged", "budget": "holding", "result": "above"}},
     "provenance": {"recordings": ["r1"], "protocol": "known_masses",
                    "sources": [{"kind": "board"}, {"kind": "sky", "floor_rad": 1.454441e-6}]},
     "validity": {"depends_on": [
       {"variable": "load", "at_measure": {"state": "known", "equals": "tube-150-750+asi533+lest-350g"}},
       {"variable": "temperature", "at_measure": {"state": "unknown"}}
     ]}}
  ],
  "prescriptions": [
    {"id": "p-axis1-imbalance", "axis": "axis1",
     "action": {"kind": "imbalance_mass", "mass_kg": 0.35, "arm_m": 0.30, "torque_sign": -1},
     "cost": {"torque": {"state": "computed", "n_m": 1.0297}, "goto_margin": {"state": "not_measured"}, "wear": {"state": "not_assessed"}},
     "justification": {"terms": ["axis1.backlash", "axis1.stiffness"]},
     "state": {"state": "applied", "history": [
       {"state": "proposed", "at": {"kind": "version", "sha256": "4be1c07a9d3f5e2b8c6a0f1e7d9b3c5a2e4f6081a3c5e7f9b1d3f5a7c9e1b3d5"}},
       {"state": "applied", "at": {"kind": "recording", "recording": "r1"}}
     ]}},
    {"id": "p-axis2-imbalance", "axis": "axis2",
     "action": {"kind": "imbalance_mass", "mass_kg": 0.20, "arm_m": 0.15, "torque_sign": 1},
     "cost": {"torque": {"state": "computed", "n_m": 0.2942}, "goto_margin": {"state": "not_measured"}, "wear": {"state": "not_assessed"}},
     "justification": {"terms": ["axis2.stiffness"]},
     "state": {"state": "proposed", "history": [
       {"state": "proposed", "at": {"kind": "this_version"}}
     ]}}
  ],
  "settings": [
    {"id": "set-axis1-current", "axis": "axis1", "kind": "current",
     "board_value": {"low_ma": 600, "high_ma": 1500},
     "previous": {"low_ma": 600, "high_ma": 1200},
     "volatile": false,
     "justification": {"terms": ["axis1.full_step"],
                       "evidence": {"kind": "compared", "candidates": [
                         {"board_value": {"low_ma": 600, "high_ma": 1200}, "sky_rms_rad": {"est": 3.376337e-6, "sigma": 2.4e-7}},
                         {"board_value": {"low_ma": 600, "high_ma": 1500}, "sky_rms_rad": {"est": 1.381932e-6, "sigma": 2.4e-7}}
                       ]}},
     "state": {"state": "proposed", "history": [
       {"state": "proposed", "at": {"kind": "this_version"}}
     ]}},
    {"id": "set-axis2-backlash", "axis": "axis2", "kind": "backlash",
     "board_value": {"arcsec": 38, "rate": 32},
     "previous": {"arcsec": 0, "rate": 32},
     "volatile": false,
     "justification": {"terms": ["axis2.backlash"],
                       "evidence": {"kind": "measured", "measured_rad": {"est": 1.822899e-4, "sigma": 5.817764e-6},
                                    "resolution_rad": 4.848137e-6}},
     "state": {"state": "validated", "history": [
       {"state": "proposed", "at": {"kind": "version", "sha256": "4be1c07a9d3f5e2b8c6a0f1e7d9b3c5a2e4f6081a3c5e7f9b1d3f5a7c9e1b3d5"}},
       {"state": "tried", "at": {"kind": "recording", "recording": "r1"}},
       {"state": "validated", "at": {"kind": "recording", "recording": "r1"}}
     ]}}
  ]
}
```

**Comment on l'a vérifié.**
- **Il se lit** : le bloc ci-dessus a été extrait de ce document et lu par un analyseur JSON strict (`python3`, module
  `json`).
- **Les règles, une à une**, par une lecture mécanique jetable écrite pour ce ticket et non livrée (le contrat n'a pas
  encore de code ; la brique de l'anneau 1 reprendra cet exemple comme cas de test, § 15) : aucun `null`, aucun nombre non
  fini ; chaque `Mesure` a un `sigma` > 0 ; les termes triés et uniques, leur `id` préfixé par leur axe ; le `domain` de
  chaque sorte ; sous `not_measured` et `not_identifiable`, ni `value`, ni `effect`, ni `remaining`, ni `validity`, et
  `needs` (et `confounded_with`) non vides ; sous les trois autres, `value`, `effect`, `provenance`, `validity`, et
  `remaining` sous `compensated` seul ; `board` cite un réglage `validated`, `prescription` une prescription `applied`,
  `prescribed` une prescription `proposed` ; le verdict d'entrée (`compensated` et `prescribed` au-dessus du budget,
  `below_budget` dessous) ; les sept sortes sur chaque axe ; chaque référence (enregistrement, étage, réglage,
  prescription, terme, origine de phase) résolue ; la raie de l'arbre d'entrée de chaque étage présente sur chaque axe ;
  chaque variable connue, `axis` présent si et seulement si elle est par axe, et alors celui du terme ; les
  dépendances minimales de chaque sorte (§ 5.5) ; une seule forme dans `at_measure` ; la dernière entrée de chaque
  historique égale à l'état.
- **Les nombres, recalculés** par la même lecture : chaque `expected_k` depuis la chaîne (1 pour l'arbre moteur, 12
  pour l'engrènement de la courroie, 0,25 et 0,5 pour la vis) ; l'effet de chaque raie (`A` et `A/√2`) et de l'erreur au
  pas complet au courant de la carte (1 200 mA) ; chaque effet en pixels (crête / 5,817764 µrad par pixel) ; chaque
  verdict contre son budget ; le couple de chaque prescription (`m·g·r`, g = 9,80665 m/s²) ; le jeu proposé de l'axe 2
  (37,6″ ± 1,2″, hors de son incertitude et au-dessus du pas de 1″ du format, écrit 38) ; le courant proposé, celui des
  deux essayés dont l'effet est le plus faible. Les autres effets (la raideur, le jeu, la résonance) ne se recalculent
  pas : leur calcul est l'algorithme de la caractérisation (§ 13). Les conversions en radians ont été faites
  à `π / 648 000` par seconde d'arc ; les effets du rapport, à 2π rad par 86 164,0905 s sur 300 s.
- **Le résultat** : toutes les règles tiennent, et vingt termes portent les cinq statuts.

## 13. Ce que ce contrat ne décide pas

- **Les algorithmes d'identification** : comment la caractérisation trouve un terme, sépare ceux qui se ressemblent,
  calcule son incertitude et l'effet des sortes que le § 6 ne définit pas par une formule (la raideur, le jeu, la
  résonance), et quand elle déclare un terme `not_identifiable`. Le contrat dit ce qui doit être vrai de son résultat,
  pas comment elle l'obtient.
- **Les protocoles** : leur contenu, leur nom (`provenance.protocol`, `needs` de `kind` `protocol` sont des identifiants
  qu'elle choisit), l'ordre des mesures, ce qu'ils font bouger (architecture fonctionnelle § 3.5, régime actif).
- **Le budget de l'utilisateur et d'où il vient** (la cible de la spec, une pose déclarée, l'échantillonnage de sa
  caméra) ; de même l'échelle de sa caméra (déclarée, ou lue par INDI). La fiche porte seulement les valeurs qui ont
  servi (§ 3).
- **Ce que le rendu fera des champs** : le format pour le maker, le guide de l'agent, le rapport rendu, leurs mots, leur
  lexique, et ce que l'agent ne doit pas dire (architecture cible § 7) viennent avec le rendu.
- **L'identité de la monture courante** et la façon dont l'utilisateur déclare la chaîne, l'optique, la caméra et la
  charge : la configuration de Cyclops et l'interface de la caractérisation (architecture fonctionnelle § 5, à écrire).
  Le contrat dit la forme de ces valeurs dans la fiche, pas comment elles y arrivent.
- **La source de la température** : aucune n'existe aujourd'hui ; tant qu'il n'y en a pas, `temperature` est `unknown` à
  la mesure (§ 5.5).
- **La représentation du chopper** (`0008`) et de la vitesse sidérale fine : elles se fixeront quand leurs trames
  entreront au CT, en mineure.
- **La conservation au-delà de la courante** : combien de versions on garde, quand on en supprime, et qui le fait.
- **La boucle, le pointage, la veille, le rendu eux-mêmes** : leurs bornes propres sans fiche, leur interface, leur
  mode ombre ; le § 9 ne dit que ce qu'ils font des champs de la fiche.

## 14. Écarts

Aucune des cinq décisions ne s'est avérée impossible à tenir. Trois points des sources ne s'accordent pas entre elles, ou
avec ce que ce contrat retient ; aucun n'est tranché ici. Deux autres (4 et 5) sont des formes que ce contrat laisse à
fixer, et que son code a dû lire (#352).

| # | Ce que dit l'une | Ce que dit l'autre | Ce que ce contrat retient | Qui le referme |
|---|---|---|---|---|
| 1 | Architecture cible § 7 : les deux règles contre la confabulation sont marquées **[H 2026-10-23]** ; le ticket les cite telles | `spec.md`, § Cyclops gère TeenAstro, « Elle sort trois choses » : les mêmes règles marquées **[A, `scratchpad.md` 2026-10-23 00:14]** ; et dans cette entrée, la règle est sous « [A] Comme l'agent qui lit peut confabuler… », dans une section titrée [H 2026-10-23] | la marque de l'architecture cible et du ticket, [H] ; la règle n'est pas redécidée, seule sa marque diffère | le scribe, au report suivant de la spec |
| 2 | Architecture fonctionnelle § 3.6, « Ce qu'on règle » : « le modèle de pointage nourri par des dizaines de résolutions », que la caractérisation propose | Architecture fonctionnelle § 3.8 : le pointage « possède les procédures : OPM » ; § 4 : en Initialisation, c'est le pointage qui commande ; spec, § OPM | le modèle de pointage n'est pas un réglage de la fiche (`settings[].kind` n'a pas de `pointing_model`) ; la liste est ouverte : il s'ajoutera en mineure si l'architecte le range là | l'architecte |
| 3 | Architecture cible § 7 : la provenance porte « la charge, le courant, la température » | Décision 3 : chaque terme porte les valeurs de sa configuration à la mesure | une seule place, `validity.depends_on[].at_measure` (§ 5.4) : c'est la même donnée, servie aux deux usages | — (une précision, pas une contradiction) |
| 4 | § 5.5 : la forme de `chopper` est « à fixer quand `0008` entrera au CT » ; § 8 : celle de `sidereal_clock`, « à fixer quand l'écriture fine sera livrée » | § 2, règle 1 et § 11, étape 1 : une valeur se lit dans sa forme, et l'écrivain ne publie pas ce qu'un lecteur ne lirait pas | en 1.0, `cyclops-fiche` refuse (`fiche_invalid`) un `chopper` connu à la mesure et un réglage `chopper` ou `sidereal_clock` : la caractérisation écrit `chopper` `unknown`, comme l'exemple ; dans une mineure plus récente, leur valeur est non lue et le terme hors domaine (§ 5.5, point 4) | la mineure qui fixera ces formes (§ 15) |
| 5 | § 5.2 : `needs` de `kind` `coverage` dit « une région du ciel ou un côté du méridien qui manque » | la seule forme donnée est le côté, `"pier_side": "east" \| "west"` | `cyclops-fiche` lit le côté seul ; une région s'ajoutera en mineure, et un lecteur 1.0 en ignorera le champ (§ 10.4) | la caractérisation, quand un protocole demandera une région |

## 15. Ce que le code devra écrire, et ce qui est écrit

**Livré** (#352) : la brique de l'anneau 1, `cyclops-fiche` (`4_Firmware/fiche/`, son `README.md`). Elle encode, décode
et valide ce format — les règles du § 2 et les formes des tables, les liens des statuts (§ 5.2) et du verdict (§ 5.3)
vérifiés, rien de recalculé —, tient la conduite du § 10.4, juge le domaine d'un terme (§ 5.5) et la phase qu'un lecteur
peut appliquer (§ 6.2), écrit une version et le pointeur en cinq étapes, et lit la version courante avec ses motifs
(§ 11). Ses tests lisent l'exemple du § 12 dans ce document, et refusent une variante fautive au moins par règle du § 2 ;
les tests nommés ci-dessous y sont tous, sauf `out_of_domain_the_loop_gives_the_term_no_weight`, qui reste au contrat de
la boucle. Ce que la brique a dû préciser là où ce contrat ne le dit pas (son `README.md` le détaille) :
- **la forme des nombres** (§ 10.3) : les chiffres significatifs les plus courts qui se relisent exactement, écrits dans
  la plus courte des formes, simple ou à exposant, la simple à égalité ; un champ entier, en entier ;
- **une liste que ce contrat ne marque ni ouverte ni fermée** (les `state` des objets, `sensor`, `level`) se lit
  fermée : rien ne dit qu'elle peut s'allonger en mineure (§ 2, règle 6) ;
- **un champ inconnu** n'est ignoré que dans une mineure plus récente que celle du lecteur ; à la sienne, ou plus
  ancienne, il est un défaut de l'écrivain (`fiche_invalid`) ;
- **la lecture** (§ 11) : le pointeur se lit avec la même conduite qu'une version ; une version que le pointeur désigne
  et qui manque, ou un fichier qui ne se lit pas, est `fiche_corrupt` ; une version d'une autre monture sous le
  répertoire de celle-ci, `fiche_invalid` ;
- **les formes que ce contrat laisse à fixer** : écarts 4 et 5 (§ 14).

**Demandé** (#340), par un ticket à part, sur ce contrat (architecture fonctionnelle § 6, l'anneau 1 : « la fiche » y
manquait) :
- **la brique de l'anneau 1** qui encode, décode et valide ce format (les règles du § 2, la conduite du § 10.4), écrit
  une version et le pointeur (§ 11), et lit la version courante ; sans politique, comme `cyclops-record` ;
- **l'exemple du § 12** comme cas de test : il doit se lire sans défaut ; et ses variantes fautives (un `value` sous
  `not_measured`, un `null`, une sorte absente, une majeure inconnue), chacune refusée avec son motif ;
- **les tests nommés** dans ce contrat : `a_not_measured_term_that_carries_a_value_is_refused`,
  `an_axis_without_a_kind_is_refused`, `a_change_of_current_takes_out_only_the_terms_that_depend_on_it`,
  `a_change_of_camera_leaves_the_worm_line_in_its_domain`, `out_of_domain_the_loop_gives_the_term_no_weight` (au
  contrat de la boucle), `a_session_phase_from_another_recording_is_not_applied`, `the_same_inputs_give_the_same_bytes`,
  `a_reanalysis_of_the_same_inputs_creates_no_new_version`,
  `an_unknown_major_is_refused_and_the_reader_runs_without_fiche`, `a_later_minor_is_read_its_unknown_fields_ignored`,
  `a_power_cut_never_leaves_a_half_written_version`.

Aucun autre contrat de `7_Docs/` ne change avec celui-ci. Quand le chopper (`0008`) et la phase moteur (`0007`)
entreront au CT, la forme de `chopper` (§ 5.5) et l'origine `electrical` (§ 6.2) s'y fixeront, en mineure de ce contrat.
