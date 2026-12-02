# Contrat de l'enregistrement

**Date** : 2026-10-24
**Dernière révision** : 2026-10-24
**Statut** : actif — écrit avant son code : le collecteur n'écrit aujourd'hui que la socket de la liaison ; les autres
sources, la passe de caractérisation qui lit les enregistrements et toute suppression n'existent pas
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-fiche.md` (§§ 5.4, 5.5, 10.3)
**Dérivé de** : les décisions de l'architecte du 2026-10-24 (ticket #353) ; dans l'atelier, tenus hors de ce dépôt :
`plans/architecture-fonctionnelle.md` (actif ; §§ 3.1, 3.3 à 3.5, 3.7, 3.11, 5, 12), `plans/architecture-cible.md`
(historique ; §§ 4 et 5, que l'architecture active cite) ; dans ce dépôt, `7_Docs/contrat-fiche.md` (« la fiche »),
`4_Firmware/record/README.md` (« le format »), `4_Firmware/collector/README.md` (« le collecteur »),
`7_Docs/contrat-socket-liaison.md` (« SOCK »), `7_Docs/contrat-teenastro.md` (« CT », § 3.1),
`7_Docs/contrat-camera-solveur.md` (« CAM »), `7_Docs/contrat-conduite.md` (« la conduite »), et la crate
`4_Firmware/messages/` (`src/liaison.rs` : l'état de la liaison, son heure)

## 0. Lire ce contrat

**Ce qu'est un enregistrement.** Les fichiers qu'écrit l'enregistreur pendant une session : chaque ligne que publient
les sources de Cyclops, telle quelle, datée et numérotée, et chaque perte qu'il voit. C'est « l'entrée de la
caractérisation, de la preuve et de tout banc » (architecture fonctionnelle § 3.4) ; une version de la fiche en est la
fonction (fiche § 10.3).

**Ce qu'il ne redit pas.** Le format des fichiers, son écrivain, sa durabilité, son lecteur, son ordre et le rejeu sont
le contrat de `4_Firmware/record/README.md` ; ce que le collecteur écrit de la liaison, ses trous et ses fichiers, celui
de `4_Firmware/collector/README.md`. Ce contrat les cite et ne les change pas. Il dit **ce qu'un enregistrement doit
porter** pour que la fiche en sorte, de quelles sources, et comment un lecteur s'en sert sans rien lire en direct.

**Qui il lie.**
- **L'enregistreur** : le collecteur (`4_Firmware/collector/`), seul (§ 1, règle 2). Il écrit tous les fichiers.
- **Les sources**, chacune par son propre contrat : ce qu'elles publient est ce qui s'enregistre. Ce contrat n'écrit
  rien dans le leur ; ce qu'il leur demande est listé au § 10, et s'écrira chez elles.
- **Les lecteurs** : la caractérisation, par ses passes (§ 2.3), la seule qui écrit la fiche ; la preuve (architecture
  fonctionnelle § 3.11) et les bancs, qui lisent les mêmes fichiers sous les mêmes règles.

**Marques.**
- Sans marque : lu dans la source citée.
- **[H]**, **[A]** : une décision de l'humain, de l'architecte, recopiée de sa source avec sa date.
- **[décision 1]** à **[décision 4]** : les décisions de l'architecte du 2026-10-24 pour ce contrat (ticket #353), dans
  l'ordre du § 1.
- **[D]** : déduit de ce qui a été lu ; le raisonnement est donné.
- **[I]** : un choix de ce contrat, là où les sources laissent le comment ouvert ; son motif est donné. Le ticket qui
  code peut le contester, en le disant.
- **[à écrire `nom`]** : le test que le ticket qui code devra écrire (§ 13).

**Les instants** sont comptés sur `CLOCK_BOOTTIME`, en nanosecondes : c'est la date de tout enregistrement (le format,
« A record ») et l'horloge des champs `…_ns` de toutes les sources (SOCK § 0 ; CAM § 0). L'heure UTC n'est jamais une
date d'enregistrement : elle se tire des enregistrements de la liaison (§ 4).

## 1. Les règles

1. **L'enregistrement est la seule entrée vivante de la caractérisation** [décision 1]. Hors de l'enregistrement,
   seules entrent les entrées déclarées de `lineage` (fiche § 3) : la parente, la déclaration, les budgets, l'échelle,
   l'algorithme. **Une valeur à la mesure ne se lit jamais en direct** : ni sur une socket, ni dans un fichier de
   `/run`, ni sur la carte. Raison : la reproductibilité (fiche § 10.3), et la réanalyse quand l'algorithme s'améliore.
   - [I] **Une passe n'ouvre aucune socket et ne lit aucune horloge** : elle lit les fichiers qu'elle désigne (§ 2.3)
     et les entrées déclarées. C'est ce qui se vérifie [à écrire `a_value_at_measure_is_read_in_the_record_never_live`].
   - [I] **Les paramètres d'une passe** — `‹silence état›` (§ 6) et tout autre — sont des constantes de sa version
     d'algorithme (`lineage.algorithm`), jamais des options : une option changerait la fiche sans changer `lineage`.
2. **Un seul enregistreur, le collecteur, s'abonne à toutes les sources** [décision 2]. Les sources n'écrivent jamais
   dans un enregistrement. Raison : un seul écrivain par fichier, une seule politique de durabilité, une seule
   comptabilité des trous. C'est déjà le plan du collecteur pour la caméra (son README, « What it does not do »).
3. **Ce qui manque se sait, et reste inconnu** [D : le collecteur, « No silent loss » ; la fiche § 2, règle 1]. Ce
   qu'une source a publié et que l'enregistrement n'a pas est un trou (§ 6) ; ce qu'un trou cache est inconnu, jamais
   supposé ni complété par la valeur d'avant.
4. **La conservation** [décision 3] : l'enregistreur ne supprime rien, et rien de ce que cite la version courante
   d'une fiche ne se supprime (§ 9). Il ne fait jamais passer l'espace libre de son disque sous un plancher, et son
   arrêt au plancher se voit dans l'enregistrement [A 2026-10-24] (§ 9).
5. **Les capteurs de banc** n'ont pas de puce choisie [décision 4] : ce contrat dit ce que leur source doit fournir
   (date, valeur, unité, axe, plancher), pas comment (§ 3.4).

## 2. La session, le run, la passe

### 2.1 La session et ses fichiers

- **Une session est une exécution du collecteur**, un *run* : ses fichiers `session-<run>-<file>.cyrec`, `<run>` sur 8
  chiffres, `<file>` sur 6, à partir de 1 ; `<run>` vaut un de plus que le plus grand run du répertoire (le collecteur,
  « The files »). Un run ouvre un fichier nouveau à la taille donnée, à une autre instance de la liaison, et après une
  erreur d'entrée-sortie.
- **Un enregistrement, au sens de la fiche** (`lineage.recordings[]`, fiche § 3), **est un fichier** : c'est lui qui a
  un nom, une taille et une somme. Une session en compte un ou plusieurs.

### 2.2 Un redémarrage du Pi commence d'autres dates, donc un autre run

- `CLOCK_BOOTTIME` repart de zéro à chaque démarrage du Pi (le collecteur, « Names ») ; le collecteur est un processus,
  et ne survit pas au démarrage : **un run ne traverse jamais un démarrage** [D]. Un redémarrage de la liaison, lui,
  garde l'horloge : il ouvre un fichier nouveau du même run, et ses fichiers se lisent ensemble.
- **Deux runs de deux démarrages ne se lisent jamais sur une même ligne de temps** [I] : le lecteur fusionne par date
  (le format, « The reader and its order »), et entremêlerait deux horloges sans rapport. Deux runs d'un même démarrage
  le peuvent. **Chaque fichier dit de quel démarrage il est** : son enregistrement `collector` de sorte `boot`, le
  premier de sa source dans le fichier, porte le `boot_id` du noyau de ce démarrage (§ 10, C2, tenue ; le collecteur,
  « The boot's identity »). **Une passe ne lit donc sur une même ligne de temps que des runs dont les fichiers portent le
  même `boot_id`** ; deux `boot_id` différents, chaque run sur la sienne [à écrire
  `two_runs_of_two_boots_are_never_merged`].
  *Remplace « mais aujourd'hui rien dans un fichier ne dit de quel démarrage il est. **Une passe lit donc chaque run sur
  sa propre ligne de temps**, jusqu'à ce que le collecteur écrive l'identité du démarrage (§ 10, C2 ; § 12, E3) » : C2
  est tenue (#375).*

### 2.3 Ce que lit une passe, et comment elle le désigne

- **Une passe désigne chaque fichier qu'elle lit** par son nom, sa taille et la somme SHA-256 de ses octets
  (`lineage.recordings[].name`, `.bytes`, `.sha256`, fiche § 3), triés par nom. Elle les donne à `Reader::open` dans
  l'ordre des noms, run par run (le collecteur, « Reading a session » ; § 2.2) : la même liste donne les mêmes
  enregistrements dans le même ordre (le format, « The reader and its order »).
- **Ce qui est lu est ce qui est désigné** [I]. Un fichier fermé (un fichier suivant de son run existe) se lit en
  entier. **Le dernier fichier d'un run encore vivant** se lit tel que `open` le trouve (le format, « Limits ») : la
  passe désigne ce début, `bytes` octets, et la somme de ces octets-là. L'écrivain ne réécrit jamais rien (le format,
  « The writer » ; test `the_file_only_grows_each_state_a_prefix_of_the_next`) : ces octets restent le début du fichier,
  et une réanalyse relit les `bytes` premiers octets, et vérifie leur somme. Il faut pour cela un lecteur borné à une
  longueur (§ 10, R1). Sans quoi la caractérisation active attendrait la fin d'un fichier de 64 Mio pour lire le
  protocole qu'elle vient de jouer.
- **Une somme qui ne correspond pas** : la passe refuse cette entrée, et ne produit aucune version [I : une version est
  la fonction de ces octets-là, pas d'autres].
- **Ce qui n'est pas lu n'existe pas pour la passe** [I]. Elle peut ne lire qu'une partie des fichiers d'un run ; une
  variable dont le dernier état est dans un fichier qu'elle ne lit pas est inconnue jusqu'à son premier état dans les
  fichiers lus (§ 6), jamais reportée. Le premier événement d'un fichier lu n'a pas à valoir 1 : ce qui précède est
  non lu, pas perdu.

## 3. Le catalogue des sources

**Les noms** sont ceux du format : 1 à 16 octets ASCII imprimables, sans espace (le format, « A record »). **La règle**
est celle que le collecteur applique à la liaison (son README, « What it writes ») [I : l'étendre à toute source qui
parle `cyclops-messages`, pour qu'une passe lise toutes les sources de la même façon] : pour un processus `p`,
- **`p.state`**, sorte `state`, daté par son `at_ns`, numéroté par son `seq` ;
- **`p.event`**, sorte `event`, de même ;
- **`p`**, les lignes qui n'ont ni date ni numéro à elles (`hello`, `gap`, `goodbye`, `response`, un type inconnu
  `unknown`, ce qui n'est pas un message `malformed`) : sorte = le type, datées à leur réception, numérotées par le
  collecteur ;
- **la charge est la ligne reçue, octet pour octet, sans son `\n`**, jamais réencodée.

Un processus dont le nom suivi de `.state` passerait 16 octets prend un nom court : **`charac`** pour la caractérisation
[I].

| Source | Sortes | Date, numéro | Contrat de la charge | Qui la produit | État |
|---|---|---|---|---|---|
| `liaison.state` | `state` | `at_ns`, `seq` | l'état de la liaison, SOCK § 3.1 (`LiaisonState`) | la liaison | **écrite aujourd'hui** par le collecteur |
| `liaison.event` | `event` | `at_ns`, `seq` | ses événements, SOCK §§ 3.2, 10.5 | la liaison | **écrite aujourd'hui** |
| `liaison` | `hello`, `gap`, `goodbye`, `response`, `unknown`, `malformed` | réception ; compte du collecteur | SOCK §§ 2, 9 | la liaison | **écrite aujourd'hui** |
| `collector` | `boot`, l'identité du démarrage, le premier de la source dans chaque fichier (ce n'est pas un trou) ; puis le nom du trou : `event_gap`, `gap`, `disconnected`, `reconnected`, `new_instance`, `refused`, `line_too_long`, `io_error`, `incompatible`, `floor` | écriture (la détection d'un trou, l'ouverture d'un fichier) ; compte du collecteur | un objet JSON du collecteur (son README, « The boot's identity », « The holes ») | le collecteur | **écrite aujourd'hui** |
| `camera.state`, `camera.event`, `camera` | comme la liaison | comme la liaison | CAM §§ 3.2, 3.3, 1 | la caméra | à venir : le ticket 2/2 du collecteur, quand la caméra sera un processus (§ 3.2) |
| `camera.frame` | `frame` | le début de la pose (`exposure.start_ns`), le `number` de la trame | les octets du fichier de la trame (CAM § 2.1) ; sa description est dans l'état qui l'annonce (§ 3.2) | la caméra ; recopiée par le collecteur | à venir |
| `solver.state`, `solver.event`, `solver` | comme la liaison | comme la liaison | CAM §§ 4.6, 4.7 | le solveur | à venir |
| `conduite.state`, `conduite.event`, `conduite` | comme la liaison | comme la liaison | la conduite §§ 3.1, 3.2 | la conduite | à venir : ni la conduite ni son abonnement n'existent (§ 3.3) |
| `charac.state`, `charac.event`, `charac` | comme la liaison | comme la liaison | l'interface de la caractérisation (architecture fonctionnelle § 5, à écrire) ; ses bornes de protocole, § 8 | la caractérisation | à venir |
| `angle.sample`, `angle.state`, `angle.event`, `angle` | `sample` ; puis comme la liaison | l'instant de la mesure ; le numéro de l'échantillon | le contrat des capteurs de banc, à écrire ; ce qu'il doit fournir, § 3.4 | le capteur d'angle | à venir |
| `accel.sample`, `accel.state`, `accel.event`, `accel` | de même | de même | de même | l'accéléromètre | à venir |
| `gyro.sample`, `gyro.state`, `gyro.event`, `gyro` | de même | de même | de même | le gyroscope | à venir |

*À la ligne `collector`, remplace « le nom du trou : `event_gap`, … `incompatible` » et « détection » : `boot` (C2) et
`floor` (C4) sont écrits (#375).*

**Une source à venir dit ce que son contrat devra fournir** (§ 10) ; ce contrat n'écrit pas sa charge.

### 3.1 La liaison (écrite)

Ce qu'elle publie aujourd'hui sert la fiche par l'état de la monture (`mount`, le dernier `:GXAS#` décodé en entier,
avec son numéro de lecture `reading` et sa date `read_at_ns`), la session, l'heure (§ 4), la raquette (`handset`) et ses
gestes. **Elle publie la configuration de la carte** que lit la fiche (#370, SOCK §§ 3.1 et 3.2, protocole `2.2`) :
l'état `configuration`, lu par `:GXCS#`, par axe, chaque valeur dans la forme `V` de la fiche, avec sa date de lecture
`read_at_ns` et sa `cause`, absent tant qu'il n'est pas lu ; l'événement `configuration_changed` à chaque valeur qui
change ; `driver` se lit dans `commissioning` (§ 5 ; § 10, S1 à S3). Elle ne publie pas encore le chopper ni la table de
phase (§ 10, S4), ni l'angle moteur daté (`:GXDS#`, architecture fonctionnelle § 3.1, « à venir ») : § 10, S5.
*Remplace « **Elle ne publie pas encore la configuration de la carte** que lit la fiche (CT § 3.1 : « Pas encore la
liaison ») : § 5 et § 10, S1 à S4. Elle ne publie pas encore l'angle moteur daté » : S1 à S3 sont tenues (#370).*

**Une série portée par un état** [D] : un état est une dernière valeur, qu'un abonné lent voit remplacée (SOCK § 3.3),
et le collecteur n'écrit aucun trou pour un saut des numéros d'état (son README, « A jump in the state numbers is not a
hole »). Les lectures `:GXAS#` qu'un état porte une à une ont pourtant leur numéro, `mount.reading` : une passe compte
celles qui manquent à la série par le saut de ce numéro (§ 6).

### 3.2 La caméra et le solveur (à venir)

- **La trame.** Le collecteur recopie, dans `camera.frame`, le fichier qu'annonce le champ `last_frame` d'un état de la
  caméra, avant que la caméra l'efface : elle n'en garde que les deux derniers (CAM § 2.1, point 5). La trame et sa
  description se joignent par l'instance de la caméra et le numéro de la trame : la description est dans le
  `camera.state` qui l'annonce, et le numéro de l'enregistrement de la trame est le sien [I : la description reste la
  ligne de la caméra, octet pour octet ; la trame, ses octets]. Les numéros des trames repartent de 1 à chaque instance
  de la caméra : un fichier nouveau, comme pour une autre instance de la liaison (§ 10, C1). **Quelles trames
  s'enregistrent** — toutes, ou une sur n — n'est pas décidé ici (§ 11) ; une trame annoncée et non recopiée est un
  trou, avec son numéro (§ 10, C3).
- **La solution** est le champ `last` de l'état du solveur, sans aucun événement par résolution (CAM §§ 4.4, 4.7) : une
  solution dont l'état a été remplacé avant d'être lu est perdue pour l'enregistrement. Le compteur `frames.resolved`
  de l'état (CAM § 4.6) le dit : une passe compte les solutions qui manquent par son saut entre deux états de la même
  instance [D] [à écrire `a_lost_solution_is_counted_from_the_solvers_counter`].
- **Le couple** objectif–capteur (`couple`, CAM § 2.5) est dans l'état de la caméra et dans chaque description de trame :
  c'est la variable `finder` (§ 5).

### 3.3 La conduite (à venir)

Son état dit le mode, actif ou suspendu, et ses motifs ; ses événements, chaque entrée, sortie, suspension et reprise
(la conduite §§ 3.1, 3.2). Une passe s'en sert pour recouper les bornes d'un protocole (§ 8) et pour choisir les fenêtres
du régime passif, que le Service a enregistrées (architecture fonctionnelle § 3.5). Aucune variable du § 5 n'en vient.

### 3.4 Les capteurs de banc (à venir)

« Un processus par capteur, pour le seul temps de la calibration, puis retiré » ; « il publie des échantillons datés sur
`CLOCK_BOOTTIME`, comme les trames, et son plancher de bruit, mesuré immobile avant de servir » ; « aucun capteur n'est
obligatoire » [H 2026-10-22, H 2026-10-23, architecture fonctionnelle § 3.3]. Le capteur d'angle en sortie,
l'accéléromètre (le LIS2DH12 de Prusa), le gyroscope plus tard (architecture cible § 4). **Aucune puce n'est choisie**
[décision 4] : ce que la source de chacun doit fournir, et rien de la façon de le faire.

| Ce que la source fournit | Ce qui doit en être vrai |
|---|---|
| **la date** de chaque échantillon | l'instant de la mesure, sur `CLOCK_BOOTTIME`, en ns — pas celui de sa réception ; une source qui date sur une autre horloge le dit, comme une trame (CAM § 2.4) |
| **la valeur** | un nombre fini par composante mesurée |
| **l'unité** | celle de la fiche, en SI : rad pour un angle, m/s² pour une accélération, rad/s pour une vitesse angulaire (les champs `floor_rad`, `floor_m_per_s2`, `floor_rad_per_s`, fiche § 5.4) |
| **l'axe** | l'axe de la monture qui porte le capteur (`axis1` ou `axis2`, ceux de la fiche § 4), et, pour un capteur à plusieurs composantes, laquelle |
| **le plancher** | un enregistrement de la source, avec sa fenêtre (§ 7) |
| **le numéro** | chaque échantillon, ou chaque paquet d'échantillons, numéroté de un en un pour l'instance du capteur : une perte se compte, comme un trou (§ 6) |

La cadence, le transport, le regroupement des échantillons, la forme de la charge et la puce sont au contrat des
capteurs de banc, à écrire.

### 3.5 Les bornes des protocoles (à venir)

Ce sont des événements de la caractérisation, dans `charac.event` : § 8.

### 3.6 Les autres sources

L'architecture en nomme d'autres : la mesure, la boucle (son état de travail « part à l'enregistrement » en fin de
session, architecture fonctionnelle § 3.7), le pointage, la caméra principale pour la preuve (§ 3.11). Elles prendront
leurs noms par la même règle. Aucune variable de la fiche n'en vient ; ce contrat ne leur demande rien de plus que les
règles du § 1 et le décompte du § 3.7.

### 3.7 Seize sources par fichier

Un fichier tient **au plus 16 sources** (`cyclops_record::format::MAX_SOURCES`). Le catalogue en compte 29 : la liaison
et le collecteur 4, la caméra 4, le solveur 3, la conduite 3, la caractérisation 3, chaque capteur de banc 4. Une séance
de caractérisation sur le ciel, sans capteur de banc, en a déjà 17. La borne ne change pas ici : § 12, E1.

## 4. L'heure

- **Les dates** sont en `CLOCK_BOOTTIME` (le format). Un redémarrage du Pi commence d'autres dates, donc un autre run
  (§ 2.2).
- **L'heure UTC de la fiche** (`lineage.recordings[].utc`, fiche § 3) **se tire des enregistrements `liaison.state` du
  fichier**, de leur champ `time` (SOCK § 8 ; `TimeState`, `4_Firmware/messages/src/liaison.rs`) : `established`,
  `board_utc` (l'heure de la carte à sa dernière lecture, en secondes depuis l'époque Unix), `read_at_ns` (la fin de
  cette lecture).
- **Comment on la tire** [I, de la règle de SOCK § 8, « L'écart » : « la carte donne des secondes entières : son heure
  est prise au milieu de la seconde lue, plus le temps écoulé depuis la lecture »]. Un état daté `at_ns` dont
  `time.established` est vrai, et qui porte `board_utc` et `read_at_ns`, établit l'heure
  `board_utc + 0,5 s + (at_ns − read_at_ns)`, à ± 0,5 s. `first` est celle du premier état du fichier qui en établit
  une, `last` celle du dernier ; chacune s'écrit `AAAA-MM-JJTHH:MM:SSZ`, tronquée à la seconde [I : une règle écrite
  pour des octets déterministes ; un chiffre de plus prétendrait une précision que la carte ne donne pas].
- **Une heure établie sur une partie du fichier seulement** — l'origine apparue en cours, ou oubliée par un redémarrage
  de la carte (SOCK § 8) — : `first` et `last` encadrent la partie établie.
- **Un fichier sans aucun état qui établisse l'heure** : `utc` vaut `{"state": "not_established"}`. **Ses
  enregistrements restent une entrée entière** : toutes leurs dates sont en `CLOCK_BOOTTIME`, et `utc` est la seule date
  d'une fiche (fiche § 3) ; rien d'autre de la fiche ne lit l'heure UTC [D]. Ce qu'une heure non établie fait aux
  termes qui comparent le ciel et la position de la carte est au contrat de la caractérisation.
- **Jamais** : l'horloge du système du Pi (chrony la règle, ou ne l'a pas encore réglée ; la liaison ne la règle pas,
  SOCK § 8), la date d'un fichier, ni son numéro de run.

[à écrire `the_utc_of_a_recording_is_the_liaisons_established_time`, `a_recording_without_established_time_has_no_utc`]

## 5. Chaque variable de la fiche a sa source

**La valeur à la mesure** d'une variable du § 5.5 de la fiche se lit ainsi [I] :
- **d'un état** : à l'instant t, la valeur du dernier état de sa source daté au plus t, de la même instance de la
  source, si elle est connue à t (§ 6) ;
- **sur une fenêtre** (une étape de protocole, § 8 ; une fenêtre du régime passif) : l'ensemble des valeurs que
  l'enregistrement montre sur elle, connu seulement si la variable est connue à chaque instant de la fenêtre (§ 6).
  La caractérisation en écrit `equals`, `one_of` ou `range` (fiche § 5.5) ; sinon `{"state": "unknown"}` ;
- **de la déclaration** : la valeur du document que désigne `lineage.declaration`, pour tous les enregistrements de la
  version (§ 12, E2) ;
- **sans source** : `{"state": "unknown"}` à la mesure (fiche § 5.5, « Ce qu'un lecteur juge », point 3).

Aucune ne se lit en direct (§ 1, règle 1). Les quinze variables du § 5.5 de la fiche, dans son ordre :

| `variable` | Par axe | D'où vient sa valeur à la mesure | Aujourd'hui | Exigence (§ 10) |
|---|---|---|---|---|
| `current` | oui | `liaison.state`, `configuration.<axe>.current` : les courants bas et haut du moteur de l'axe, en mA (`:GXCS#`, octets 0 à 15 pour le moteur 1, 16 à 31 pour le moteur 2, CT § 3.1) | publiée (#370) | S1, S2 |
| `reduction` | oui | `liaison.state`, `configuration.<axe>.reduction` : la réduction × 1000 (`:GXCS#`) | publiée (#370) | S1, S2 |
| `steps_per_turn` | oui | `liaison.state`, `configuration.<axe>.steps_per_turn` : les pas par tour (`:GXCS#`) | publiée (#370) | S1, S2 |
| `microsteps` | oui | `liaison.state`, `configuration.<axe>.microsteps` : l'exposant des micropas (`:GXCS#`, la même lecture que le point `microsteps` de la mise en service) | publiée (#370) | S1, S2 |
| `reversed` | oui | `liaison.state`, `configuration.<axe>.reversed` : `:GXCS#`, drapeaux du moteur, bit 0 | publiée (#370) | S1, S2 |
| `silent` | oui | `liaison.state`, `configuration.<axe>.silent` : `:GXCS#`, drapeaux du moteur, bit 1 — le mode avec lequel le driver tourne : `:SXMm` n'écrit que l'EEPROM, lu au redémarrage de la carte | publiée (#370) | S1, S2 |
| `chopper` | oui | **aucune source aujourd'hui** : `0008` n'est pas au CT (fiche § 5.5) ; puis `liaison.state`, sa lecture | `unknown` | S4 |
| `phase_table` | oui | **aucune source aujourd'hui** : TeenAstro #104 n'est pas au CT ; puis `liaison.state`, la somme de la table chargée, ou `"none"` lu | `unknown` | S4 |
| `backlash_setting` | oui | `liaison.state`, `configuration.<axe>.backlash_setting` : le jeu en ″ et sa vitesse en × sidéral (`:GXCS#`) | publiée (#370) | S1, S2 |
| `driver` | non | `liaison.state`, `commissioning.points.hardware.read` : `driver` (`:GVb#`) et `board` (`:GVB#`), CT § 3.1 ; `V` vaut `{"axis_driver": <driver>, "board": <board>}` | publiée (#363) | S3 |
| `optics` | non | `lineage.declaration` | la déclaration, quand l'interface la recevra (fiche § 13) | K2 ; § 12, E2 |
| `camera` | non | `lineage.declaration` ; une source INDI, quand elle existera (fiche § 13), s'ajoutera au catalogue | la déclaration | K2 ; § 12, E2 |
| `finder` | non | `camera.state`, `couple` (CAM §§ 2.5, 3.2) ; le même dans la description de chaque trame | la caméra n'est pas enregistrée : `unknown` | C1, C3 |
| `load` | non | `lineage.declaration` | la déclaration | K2 ; § 12, E2 |
| `temperature` | non | **aucune source aujourd'hui** (fiche § 13) | `unknown` | aucune : une source viendra avec son propre contrat, et s'ajoutera ici |

*Remplace, aux lignes `current` à `backlash_setting`, « la configuration lue » et les lectures une à une (« ou
`:GXMGR#`, `:GXMGD#` »…), et « non publiée : `unknown` » ; à la ligne `driver`, « `versions` : `:GVb#`, `:GVB#` (CT
§ 3.1) » et « `versions` ne porte que `:GVP#` et `:GVN#` : `unknown` » : S1 et S2 sont tenues par l'état `configuration`,
lu par `:GXCS#` seul ; `driver` se lit dans la mise en service, qui lit déjà `:GVb#` et `:GVB#`, sans copie dans
`versions` (décisions 1 et 3 de l'architecte du 2026-10-24, #370).*

**Vérifié** : chaque ligne de la table du § 5.5 de la fiche a sa ligne ici, et aucune ne se lit en direct.

**La forme de la valeur** est celle de la colonne « Valeur » de la fiche (§ 5.5), telle que la carte la donne : la
liaison la publie telle que lue (S1), et l'égalité se juge sur cette forme, exactement. L'axe 1 est le moteur 1 de
`:GXCS#` et les lectures `…R#` ; l'axe 2, le moteur 2 et les lectures `…D#` (CT § 3.1).

## 6. Les trous, et ce qu'ils valent pour une passe

**La règle** [décision 1, et le § 1, règle 3] : **une variable dont la dernière valeur avant la mesure est tombée dans
un trou est inconnue, et non supposée.** Précisément [I] : la valeur d'une variable portée par un état est connue à
l'instant t s'il existe un état de sa source daté d ≤ t, de la même instance, **et** qu'aucun trou de cette source ne
touche l'intervalle [d, t], **et** que t − d ≤ `‹silence état›`. Sur une fenêtre, elle doit l'être à chaque instant.

**Ce qu'une passe tient pour un trou**, et sur quel intervalle :

| Ce que montre l'enregistrement | Ce qui est perdu | Sur quel intervalle |
|---|---|---|
| `collector` `disconnected`, jusqu'au `hello` suivant (`reconnected` ou `new_instance`) | les états de la source ; ses événements, sauf ceux que `since` a rendus (un `reconnected` sans `gap` les a tous) | de la dernière ligne reçue avant la coupure au `hello` du retour |
| `collector` `event_gap`, `gap` ; `refused` d'un événement | les événements `first` à `last` (son `seq`, pour `refused`) | du dernier événement reçu avant eux au premier reçu après |
| `collector` `refused` d'un état ; `line_too_long` | une ligne : un état manquant, ou un événement, que montre aussi le saut de leurs numéros | la règle du silence ci-dessous |
| `collector` `new_instance` | les événements de l'instance précédente après `last_event` ; rien d'elle ne passe à la nouvelle [I] | du dernier enregistrement de l'ancienne au `hello` de la nouvelle |
| `collector` `incompatible` | tout de cette instance de la source, sauf son `hello` | toute l'instance |
| `collector` `io_error` ; un fichier qui finit `End::Torn` ou `End::Defect` (le format, « A power cut, an altered byte ») | les enregistrements qui ne sont pas dans le fichier : au plus ceux d'après le dernier `sync` (`synced`) | du dernier enregistrement entier du fichier au premier du suivant |
| un corps altéré, `ReadError::BodyChecksum` (le format) | cet enregistrement, à sa place | comme un état ou un événement manquant |
| **un silence** : deux `liaison.state` successifs à plus de `‹silence état›` l'un de l'autre | les états | l'intervalle entre eux, **même sans aucun enregistrement `collector`** : le cas d'une liaison vivante mais figée (le collecteur, « Limits ») |
| **une série qui saute** : `mount.reading` (§ 3.1), le numéro des trames, `frames.resolved` du solveur (§ 3.2), le numéro des échantillons d'un capteur (§ 3.4), qui avance de plus de un, dans la même instance | les lectures, trames, solutions ou échantillons d'entre deux, perdus pour leur série ; l'état, lui, reste une dernière valeur valide | entre les deux |
| `collector` `floor` : l'arrêt du collecteur au plancher d'espace libre (§ 9 ; C4), le dernier enregistrement de son run | tout ce que les sources publient après lui | de lui au `boot` du premier fichier du run suivant, du même démarrage ; sans run suivant de ce démarrage, jusqu'à la fin de ce qui est lu |
| un fichier non lu par la passe (§ 2.3) | ce qu'il porte | ses dates |

**`‹silence état›` vaut 1 s** [I : quatre périodes de publication de la liaison, 250 ms, SOCK § 3.1 ; le double de son
gel, `loop_froze`, 500 ms, SOCK § 6]. Pour une autre source qui publie son état toutes les 250 ms (CAM §§ 3.2, 4.6 ; la
conduite § 3.1), la même valeur ; **pour le solveur**, qui ne publie rien pendant une résolution (CAM § 4.6), aucun
silence n'est un trou : ses solutions se comptent par la série.

**Une variable que sa source annonce aussi par un événement** à chaque changement (S2, pour la configuration de la
carte) reste connue à travers un trou de ses états si aucun événement de sa source ne s'est perdu sur ce trou et que
l'instance est la même [I : la suite des événements prouve qu'elle n'a pas changé]. La configuration de la carte l'est
depuis #370 (`configuration_changed`, SOCK § 3.2) ; une perte de session la rend absente, ce que dit `session_lost`, un
événement de la même suite. Les autres variables ne le sont pas : pour elles, la règle est stricte.
*Remplace « Aujourd'hui aucune ne l'est : la règle est stricte. » : S2 est tenue (#370).*

[à écrire `a_value_whose_last_state_fell_in_a_hole_is_unknown`]

## 7. Le plancher d'un capteur

« Chaque capteur est mesuré seul avant de servir : posé immobile, on enregistre son plancher de bruit et la dérive de
son zéro » [A 2026-10-23, architecture cible § 4] ; « le plancher est celui que le capteur a mesuré, posé immobile, avant
de servir » (fiche § 5.4).

**Le plancher est un enregistrement de la source du capteur, avec sa fenêtre** : un événement de `<capteur>.event`
[I : numéroté, sa perte est un trou, § 6], qui porte au moins la fenêtre (`start_ns`, `end_ns`, sur `CLOCK_BOOTTIME`),
le plancher de chaque composante dans son unité (§ 3.4), et la dérive du zéro sur la fenêtre. **Les échantillons de la
fenêtre sont dans le même enregistrement** (`<capteur>.sample`) : la caractérisation peut refaire le calcul, et son
contrat dit si elle le fait. Un plancher vaut pour les échantillons qui le suivent, de la même instance du capteur,
jusqu'au plancher suivant [I : « avant de servir »] ; un capteur sans plancher valide n'entre dans la provenance d'aucun
terme.

**L'immobilité, vérifiée dans le même enregistrement, d'après les états de la liaison** [I]. Sur la fenêtre
W = [`start_ns`, `end_ns`] du plancher, la caractérisation exige, sans quoi elle **refuse le plancher** :

1. **La liaison connue sur W** (§ 6) : aucun trou de `liaison.state`, aucun silence ; une lecture `:GXAS#`
   (`mount.read_at_ns`) au plus tard à `start_ns`, une au plus tôt à `end_ns`, et entre elles, deux lectures
   successives jamais à plus de `‹silence état›`. Inconnue n'est pas immobile.
2. **La session ouverte** : `session` vaut `identified` dans chaque état de W.
3. **Rien ne bouge, ni ne peut bouger, à chaque lecture de W** (`mount.status`, SOCK § 3.1, CT § 5.3) : `motors` vrai
   (un axe sans moteur est libre, et son mouvement ne se lit pas), `tracking` faux, `slewing` faux, `goto_state` à 0,
   `spiral` faux, `park` différent de 1 (en train de se parquer), `guiding.state` à 0, `guiding.axis1` et
   `guiding.axis2` à 0 ; et `handset.moving` vide.
4. **Quand la liaison publiera l'angle moteur** (S5) : `pos + backlash_movedSteps` de chaque axe le même à chaque
   lecture de W (CT § 3.4, l'instantané). C'est alors la preuve directe ; les drapeaux du point 3 ne disent que ce qui
   a été commandé.

**Ce que la vérification ne voit pas** : un choc, le vent, une main sur le tube, moteurs tenus. Les drapeaux disent
qu'aucun mouvement n'a été commandé ; une perturbation se voit dans les échantillons du capteur lui-même, et ce qu'on en
fait est au contrat de la caractérisation.

**Le plancher du ciel** (`{"kind": "sky", "floor_rad": …}`, fiche § 5.4) a la même forme — une fenêtre de sa source,
dans le même enregistrement —, mais son « immobile » n'est pas celui de la monture : la monture suit, et rien d'autre ne
bouge. Le contrat de la caractérisation l'écrira (§ 11).

[à écrire `a_floor_measured_while_the_mount_moves_is_refused`, `a_floor_whose_window_falls_in_a_hole_is_refused`]

## 8. Les bornes d'un protocole

Le protocole qui a mesuré un terme est nommé dans sa provenance (`provenance.protocol`, fiche § 5.4) ; son contenu, son
nom et ce qu'il fait bouger sont au contrat de la caractérisation, à écrire (fiche § 13). **Ses bornes sont des
enregistrements** : des événements de la caractérisation, dans `charac.event` [I : un événement est numéroté, une borne
perdue est un trou, jamais un protocole qui paraît continuer].

**La forme minimale** [I], le `body` de trois sortes d'événement :

| `kind` | `body` | Ce qu'il borne |
|---|---|---|
| `protocol_started` | `protocol` : l'identifiant du protocole, celui que portera `provenance.protocol` ; `execution` : l'identifiant de cette exécution, unique pour l'instance de la caractérisation — le `seq` de cet événement | son début |
| `protocol_step` | `execution` ; `step` : son rang, de 1, de un en un ; `name` : le nom de l'étape, que le protocole choisit | le début de l'étape ; elle finit au début de la suivante, ou à la fin de l'exécution |
| `protocol_ended` | `execution` ; `outcome` : `completed` (réussie) ou `aborted` (abandonnée) ; `reason` : un motif de la table unique, ou ce que l'utilisateur a dit | sa fin |

Leurs dates sont celles des événements (`at_ns`). **La fenêtre d'une étape** est donc [l'`at_ns` de son
`protocol_step`, l'`at_ns` de la borne suivante de la même exécution].

**Ce qu'une passe en fait** [I] :
- **Une exécution sans sa fin** dans les fichiers lus (la caractérisation morte, le fichier coupé, un trou sur sa fin)
  n'est ni réussie ni abandonnée : la passe la tient pour **abandonnée**. Une fin qu'on n'a pas vue n'est pas un succès
  [à écrire `an_execution_without_its_end_is_aborted`].
- **Une borne perdue** dans un trou de `charac.event` rend inconnue la fenêtre des étapes qu'elle bornait.
- **Le recoupement par la conduite** : une exécution se tient dans le mode `characterisation`, actif, détenu par la
  caractérisation (la conduite §§ 3.1, 3.2). À une suspension (la conduite § 5, lignes 10, 12 et 15), « le protocole en
  cours recommence ; ce qu'il a déjà enregistré reste utilisable » [A, la conduite § 5, ligne 11] : l'exécution
  interrompue finit `aborted`, ses étapes finies restent des fenêtres valides, et la reprise est une exécution nouvelle.
  Ce que fait la caractérisation d'une exécution que les états de la conduite contredisent est à son contrat.

**Le régime passif n'a pas de bornes.** Il lit ce que le Service a enregistré, sans rien bouger (architecture
fonctionnelle § 3.5) : ses fenêtres sont celles que la passe choisit dans l'enregistrement (le mode `service` de la
conduite, par exemple). Son `provenance.protocol` est le nom que la caractérisation donne à son analyse passive (fiche
§ 13), sans aucun enregistrement de bornes derrière lui.

## 9. La conservation

- **L'enregistreur ne supprime rien** [décision 3] ; il ne réécrit rien non plus (le format, « The writer » ; le
  collecteur, « The files »).
- **Une suppression, quand elle viendra, ne touchera jamais un enregistrement que cite la version courante de la fiche
  d'une monture** [décision 3] : un fichier dont le nom figure dans `lineage.recordings` de la version que désigne
  `current.json`, pour chaque monture du répertoire des fiches (fiche § 11). Raison : une version doit rester
  réanalysable sur sa propre entrée. Le nom suffit à protéger [I] : un fichier qui porte le nom cité porte les octets
  cités, ou au moins leur début (§ 2.3) [à écrire `a_recording_cited_by_the_current_fiche_is_not_deleted`].
- **Ce que la règle demande au déploiement** : le répertoire du collecteur (`--dir`) survit à un redémarrage, comme les
  fiches (fiche § 11) — jamais sous `/run` ni dans un `tmpfs` (§ 10, D1) [D : sans quoi un enregistrement cité
  disparaît avec le démarrage, et aucune suppression n'y est pour rien].

**L'espace libre : un plancher dans le collecteur, pas une partition** [A 2026-10-24].
- **Le collecteur ne fait jamais passer l'espace libre du système de fichiers de son répertoire (`--dir`) sous un
  plancher, et l'arrêt qui en résulte se voit dans l'enregistrement** (§ 10, C4). Raison [I] : les autres écrivains
  durables du même disque doivent encore pouvoir écrire — les fiches (fiche § 11), l'EEPROM de la raquette
  (`/var/lib/cyclops-shc`, `4_Firmware/image/README.md`). Le collecteur le tient (#375 ; son README, « The free-space
  floor ») : à l'arrêt, il écrit `floor`, le rend durable et sort avec le statut 3 ; le superviseur le relance comme
  tout processus mort, et chaque relance sous le plancher ne crée aucun fichier.
  *Remplace « Aujourd'hui, sur un disque plein, le collecteur sort avec le statut 1, et le superviseur le relance (le
  collecteur, « An I/O error ») : il n'abîme rien de ses propres fichiers, mais il a pris toute la place qu'il partage
  avec eux » : C4 est tenue (#375).*
- **L'espace libre** est celui qu'un écrivain sans privilège peut encore prendre [I : la raquette écrit son EEPROM sous
  son propre utilisateur, sans capacité (`cyclops-shc`, `4_Firmware/image/README.md`, « The start, the users, the UART,
  the journal ») ; l'espace que le système de fichiers réserve à root ne lui sert pas].
- **L'arrêt se voit dans l'enregistrement** [I : un arrêt qui ne se lirait que sur la sortie d'erreur serait une perte
  silencieuse pour une passe, § 1, règle 3] : avant qu'un enregistrement ne fasse passer le plancher, le collecteur
  écrit à sa place l'arrêt, le rend durable, et s'arrête ; ce que les sources publient ensuite est un trou (§ 6). Le
  plancher compte la place de cet arrêt. Un collecteur qui démarre sous le plancher n'ouvre aucun fichier et le dit sur
  sa sortie d'erreur : le temps qui suit reste dans le trou qu'a ouvert l'arrêt (§ 6).
- **La valeur du plancher n'est pas fixée ici** : elle est de la configuration du collecteur (§ 11), `--floor-bytes`,
  64 Mio par défaut ; l'image produit la fixe à 160 Mio, et son README dit pourquoi elle suffit
  (`4_Firmware/image/README.md`, « The collector's directory and its floor »).
  *Remplace « et le ticket qui code le collecteur la fixe » (#375).*
- **Il n'y a pas de partition dédiée** [A 2026-10-24]. Raison : Cyclops tourne pareil sur tout Linux, quelle que soit
  l'architecture, et l'image Buildroot du Pi n'est qu'un transport (dans l'atelier, `spec.md`, ligne « Plateforme »
  [H 2026-10-12]) ; une partition de données n'existerait que sur l'image du Pi, quand le plancher, dans le collecteur,
  vaut partout où il tourne. Le répertoire du collecteur partage donc son système de fichiers avec les autres
  écrivains durables : sur l'image, la seconde partition de la carte (fiche § 11).
- **Le plancher n'est pas une politique de suppression.** Arrêté au plancher, le collecteur ne supprime rien (décision
  3) : il cesse d'écrire, et l'enregistrement s'arrête là jusqu'à ce que de la place revienne. Qui supprime, et quand,
  reste ouvert (ci-dessous).

**Ce qu'elle laisse ouvert** (fiche § 13 ; décision 3) :
- **ce que cite une version ancienne** : une réanalyse de la version courante relit ses propres enregistrements,
  protégés ; refaire une version plus ancienne (fiche § 10.1) demande les siens, qu'aucune règle ne protège ;
- **l'espace disque** : la liaison seule, mesurée sur l'hôte contre la fausse monture en suivi, écrit 59 Mo par heure
  (58 968 903 octets, sur 10 minutes ; le collecteur, « Limits ») ; ni le débit ni la durée d'un `sync` ne sont mesurés
  sur la carte SD du Pi. Les trames, si toutes s'enregistrent, en font l'essentiel — 1 984 512 octets par trame de
  l'IMX296 (CAM § 2.1), une par seconde, soit environ 7,1 Go par heure [D] ;
  le plancher (ci-dessus) borne ce que l'enregistrement en prend, il ne dit pas la place qu'il lui faut ;
- **qui supprime, et quand** : le plancher ne le décide pas (ci-dessus) ;
- **un enregistrement que n'a encore cité aucune version** (une session tout juste enregistrée, avant sa passe) : cette
  règle ne le protège pas ;
- **les numéros de run** : `<run>` vaut un de plus que le plus grand du répertoire (le collecteur, « Names ») ; supprimer
  les fichiers du plus grand run ferait reprendre son numéro, et un fichier nouveau prendrait le nom d'un fichier
  supprimé qu'une version ancienne cite. La somme le montrerait (§ 2.3) ; la suppression devra s'en garder.

## 10. Les exigences posées aux autres contrats

Elles sont listées ici, **pas écrites dans ces contrats** : chacune s'y écrira par le ticket qui touche son code.

| # | Contrat | Ce qu'il devra dire | Pour |
|---|---|---|---|
| S1 | SOCK § 3.1 | La liaison publie dans son état **la configuration de la carte** que lisent les variables de la fiche, par axe : de `:GXCS#` (ou des lectures `:GXM{G,S,B,b,M}{R,D}#`), la réduction × 1000, les pas par tour, le jeu en ″ et sa vitesse, les courants bas et haut en mA, l'exposant des micropas, les drapeaux sens et silencieux — **dans la forme `V` de la fiche § 5.5, telle que lue** —, avec sa date de lecture ; lue à chaque ouverture de session, et de nouveau après tout ce qui peut la changer (une opération qui l'écrit, une trame de réglage relayée, SOCK § 10.2, un redémarrage de la carte) ; **absente tant qu'elle n'est pas lue** [I : une valeur par défaut serait un zéro que la fiche interdit, fiche § 2, règle 1]. **Tenue** (#370) : l'état `configuration` de SOCK § 3.1, de `:GXCS#` seul, relu aux occasions des micropas de la mise en service (`7_Docs/contrat-mise-en-service.md` § 3.3) ; une lecture qui échoue garde la dernière bien lue et sa date | `current`, `reduction`, `steps_per_turn`, `microsteps`, `reversed`, `silent`, `backlash_setting` (§ 5) |
| S2 | SOCK § 3.2 | Un événement à chaque changement de la configuration lue, avec l'avant et l'après. **Tenue** (#370) : `configuration_changed`, un par axe, l'avant et l'après de chaque valeur, la cause de la lecture ; la première lecture de la session en est un | un état remplacé, ou perdu dans un trou, ne laisse aucune trace d'un changement ; un événement numéroté fait de sa perte un trou (§ 6) ; la conduite y lit aussi « la configuration change hors de Cyclops » (la conduite § 5, ligne 15) |
| S3 | SOCK § 3.1 | `commissioning.points.hardware.read` porte `:GVb#` et `:GVB#`, `driver` et `board` : la fiche y lit `driver`, `V` = `{"axis_driver": <driver>, "board": <board>}`. **Tenue** (#363). *Remplace « `versions` porte `:GVb#` et `:GVB#` » : la mise en service les lit et les publie déjà, et `versions` ne change pas, sans copie (décision 3 de l'architecte du 2026-10-24, #370).* | `driver` |
| S4 | SOCK § 3.1, avec le CT | Quand `0008` et TeenAstro #104 entreront au CT : la lecture du chopper et la somme de la table de phase chargée (ou son absence, lue), sous S1 et S2 | `chopper`, `phase_table` |
| S5 | SOCK § 3.1 | L'angle moteur daté (`:GXDS#`, CT § 3.4 ; l'étape 3 de l'ordre, architecture fonctionnelle § 12), chaque lecture avec son numéro et sa date, pour qu'une lecture perdue se compte (§ 6) | l'immobilité d'un plancher (§ 7) ; la série principale de la caractérisation |
| C1 | `4_Firmware/collector/README.md` | S'abonner à chaque source du § 3, sous les noms du catalogue ; pour toute source dont les numéros repartent (une autre instance), la règle de la liaison : un fichier nouveau | §§ 3, 5 |
| C2 | `4_Firmware/collector/README.md` | Écrire dans chaque fichier l'identité du démarrage du Pi [I : le `boot_id` du noyau, `/proc/sys/kernel/random/boot_id`, change à chaque démarrage et se lit sans privilège]. **Tenue** (#375) : l'enregistrement `collector` de sorte `boot`, `{"boot_id": …}`, le premier de sa source dans chaque fichier (le collecteur, « The boot's identity ») | lire ensemble les runs d'un même démarrage (§ 2.2 ; § 12, E3) |
| C3 | `4_Firmware/collector/README.md` (le ticket 2/2, la caméra) | Recopier dans `camera.frame` chaque trame annoncée qu'il garde, jointe à sa description par l'instance et le numéro ; une trame annoncée et non recopiée — fichier déjà effacé, ou laissée par sa politique — est un trou, avec ses numéros | § 3.2 ; § 6 |
| C4 | `4_Firmware/collector/README.md` | Ne jamais faire passer l'espace libre du système de fichiers de `--dir` — celui qu'un écrivain sans privilège peut encore prendre — sous un plancher, paramètre de sa configuration dont ce ticket fixe la valeur ; avant qu'un enregistrement ne le fasse passer, écrire à sa place l'arrêt au plancher (un enregistrement de `collector` qui dit le plancher et l'espace libre), le rendre durable, et s'arrêter sans rien supprimer ; sous le plancher au démarrage, n'ouvrir aucun fichier et dire pourquoi sur la sortie d'erreur. Son statut de sortie, et ce que le superviseur fait d'un collecteur arrêté au plancher, sont à ce ticket. **Tenue** (#375) : `--floor-bytes` ; l'arrêt est l'enregistrement `floor` (le plancher, l'espace libre lu, ce qu'il fallait, l'enregistrement non écrit), rendu durable ; le statut 3 ; le superviseur le relance comme tout processus mort, chaque relance sous le plancher sans fichier (le collecteur, « The free-space floor ») | § 9 ; § 6 |
| R1 | `4_Firmware/record/README.md` (« The API » : une fonction, pas le format) | Un lecteur qui ne lit d'un fichier que ses n premiers octets | désigner et relire le début d'un fichier encore écrit (§ 2.3) |
| K1 | le contrat de la caractérisation, à écrire | Les bornes de ses protocoles, dans la forme du § 8, comme événements de sa socket | § 8 |
| K2 | le contrat de la caractérisation, à écrire | Les déclarations de l'utilisateur, publiées et donc enregistrées, chacune datée : une prescription appliquée ou refusée (« l'enregistrement le porte », fiche § 7), un réglage essayé, validé ou refusé (fiche § 8), un changement de l'optique, de la caméra ou de la charge | fiche §§ 7, 8 ; `optics`, `camera`, `load` (§ 12, E2) |
| B1 | le contrat des capteurs de banc, à écrire | Ce que dit le § 3.4 (date, valeur, unité, axe, numéro) et le plancher du § 7 | §§ 3.4, 7 |
| D1 | le déploiement (`4_Firmware/image/`, et tout autre) | Le répertoire du collecteur durable : il survit au redémarrage. **Tenue** par l'image produit (#375) : `/var/lib/cyclops-collector`, sur son système de fichiers racine (ext4), vérifié au build ni sous `/run` ni dans un `tmpfs` ; un autre déploiement le tient à son tour | § 9 |

## 11. Ce que ce contrat ne décide pas

- **Le format des fichiers**, l'écrivain, la durabilité, le lecteur : `4_Firmware/record/README.md`, inchangé. **Le code
  et la configuration du collecteur**, dont sa cadence de `sync`, la taille de ses fichiers et la valeur de son plancher
  d'espace libre (§ 9, C4).
- **Quelles trames s'enregistrent** (toutes, une sur n, autour d'un protocole), et la cadence des capteurs de banc : le
  ticket qui les enregistre, sous la règle qu'une trame ou un échantillon manquant se compte (§ 6).
- **Les puces des capteurs de banc**, leur transport, la forme de leur charge (décision 4).
- **Les algorithmes et les protocoles** de la caractérisation : ce qu'elle fait d'une fenêtre, comment elle calcule un
  plancher, ce qu'elle fait d'une exécution que la conduite contredit, l'immobilité du ciel pour son plancher, l'effet
  d'une heure non établie sur les termes du ciel (fiche § 13).
- **La politique de suppression** : qui, quand, combien, et ce qu'elle garde au-delà de la règle du § 9.
- **L'interface de la caractérisation** et la façon dont l'utilisateur déclare sa chaîne, son optique, sa caméra, sa
  charge (fiche § 13) : ce contrat ne dit que ce que l'enregistrement doit en porter (K1, K2).

## 12. Écarts

Aucune des quatre décisions ne s'est avérée impossible à tenir. Ce qui ne s'accorde pas entre les sources, ou avec ce
que ce contrat retient ; aucun n'est tranché ici.

| # | Ce que dit l'une | Ce que dit l'autre | Ce qui vaut en attendant | Qui le referme |
|---|---|---|---|---|
| E1 | Le format : au plus 16 sources par fichier (`cyclops_record::format::MAX_SOURCES`), une borne que ce contrat ne change pas (ticket #353, contrainte) | Le catalogue (§ 3.7) : 29 sources ; une séance sur le ciel, sans capteur de banc, en a déjà 17 | Aucun enregistrement d'aujourd'hui ne l'atteint : le collecteur en écrit 4. Un ticket qui ajoute des sources au collecteur s'arrête à 16 et le dit. Les voies possibles, sans en choisir : plusieurs fichiers écrits ensemble par run (le lecteur fusionne déjà plusieurs fichiers), une version majeure du format, ou une séance qui n'enregistre pas tout à la fois | l'architecte, avec le ticket du collecteur qui passera 16 |
| E2 | Fiche § 5.5 : `optics`, `camera`, `load` viennent de « la déclaration de l'utilisateur » ; fiche § 3 : `lineage.declaration` est un seul document par version | Fiche §§ 7 et 12 : la charge peut changer **au cours** d'un enregistrement (l'exemple pose le lest prescrit dans `r1`, et une prescription `applied` est « portée par l'enregistrement ») ; une version peut lire plusieurs nuits | `lineage.declaration` vaut pour tous les enregistrements de la version ; une passe ne lit ensemble que des enregistrements faits sous une même déclaration, et un changement déclaré fait une autre passe. Ce que l'enregistrement portera (K2) n'existe pas encore | l'architecte, avec le contrat de la caractérisation (K2) |
| E3 | Le collecteur, « The files » : « Several runs read together just as well » | § 2.2 : deux runs de deux démarrages, sur `CLOCK_BOOTTIME`, ne se lisent pas sur une même ligne de temps ; aucun fichier ne dit son démarrage | une passe lit chaque run sur sa propre ligne de temps | **fermé** (#375) : chaque fichier porte son `boot_id` (C2), et la phrase du README dit maintenant que plusieurs runs se lisent ensemble s'ils sont d'un même démarrage, jamais de deux |
| E4 | Fiche § 5.5, colonne « La valeur courante, d'où » : seule `current` est marquée « par la liaison (à venir) » ; `reduction`, `steps_per_turn`, `microsteps`, `backlash_setting` nomment leurs lectures (`:GXMGR#`…) comme si elles étaient publiées | CT § 3.1, « Pas encore la liaison » : « Aujourd'hui, la liaison ne les envoie pas » ; SOCK § 3.1 n'en publie aucune | `unknown` à la mesure pour chacune (§ 5) | **fermé** (#370) : S1 est tenue, chacune est publiée (§ 5) ; la colonne de la fiche n'a pas à changer pour autant |
| E5 | Fiche § 3 : `.bytes` et `.sha256` sont « sa taille et la somme SHA-256 de ses octets » | § 2.3 : le dernier fichier d'un run vivant est désigné par son début | — une précision, pas une contradiction : ce qui est désigné est ce qui est lu, et le format garantit qu'un début reste un début | — |
| E6 | Le collecteur : « A jump in the state numbers is not a hole » | § 6 : un saut de `mount.reading`, des numéros de trame, de `frames.resolved`, perd des éléments de leur série | — une précision : l'état reste une dernière valeur valide ; c'est la série qu'il porte qui perd des éléments | — |

## 13. Ce que le code devra écrire

Par des tickets à part, sur ce contrat :
- **la passe de caractérisation** (architecture fonctionnelle § 12, étape 3) : les tests
  `a_value_at_measure_is_read_in_the_record_never_live` (une configuration dans l'enregistrement, une autre en direct :
  la fiche porte celle de l'enregistrement, et la passe n'ouvre aucune socket),
  `a_value_whose_last_state_fell_in_a_hole_is_unknown`, `a_floor_measured_while_the_mount_moves_is_refused`,
  `a_floor_whose_window_falls_in_a_hole_is_refused`, `an_execution_without_its_end_is_aborted`,
  `a_lost_solution_is_counted_from_the_solvers_counter`, `the_utc_of_a_recording_is_the_liaisons_established_time`,
  `a_recording_without_established_time_has_no_utc`, `two_runs_of_two_boots_are_never_merged` ;
- **la suppression**, quand elle viendra : `a_recording_cited_by_the_current_fiche_is_not_deleted` ;
- **le plancher d'espace libre du collecteur** (C4) : `the_collector_never_takes_free_space_below_its_floor`,
  `the_stop_at_the_floor_is_in_the_record` — **écrits** (#375, `4_Firmware/collector/tests/collector.rs`) ;
- **les exigences du § 10**, chacune par le ticket de son contrat.

Aucun autre contrat de `7_Docs/` ne change avec celui-ci, sauf les trois renvois de la fiche (§§ 5.4, 5.5, 10.3).
