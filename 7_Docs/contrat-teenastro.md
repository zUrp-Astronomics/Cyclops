# Contrat d'interface Cyclops ↔ TeenAstro 1.6.11 et 1.6.12

**Date** : 2026-10-11
**Dernière révision** : 2026-10-25
**Statut** : actif — contrat du dialogue de Cyclops sur le port raquette de TeenAstro ; la liaison
(`4_Firmware/liaison/`, #142) s'écrit contre lui, et se teste contre la fausse monture ; le driver
INDI de #82, que le § 0 tenait aussi, est sorti du dépôt (#364)
**Référencé par** : `7_Docs/README.md`, `CLAUDE.md`, `7_Docs/degradation-sync-teenastro.md`,
`7_Docs/contrat-socket-liaison.md`, `4_Firmware/fake-mount/README.md`,
`4_Firmware/liaison/README.md` et le code de la liaison (`4_Firmware/liaison/src/`)
**Dérivé de** : code du firmware TeenAstro, dépôt `https://github.com/charleslemaire0/TeenAstro`,
branche `Release_1.6` : la carte principale aux commits `efe66bd9cc2c692418b5557efcceeed80137e894`
(version 1.6.11) et `dbf2e369a547dfb0f01c22679fc95dddc1e78a20` (version 1.6.12), la raquette au
premier, `efe66bd` ; le firmware 1.6.12 compilé sur l'hôte, la fausse monture
`4_Firmware/fake-mount/`, et ses tests ; le relais du driver INDI de #82
(`4_Firmware/indi_cyclops_teenastro/src/` au commit `8b1c9f1`, le driver sorti du dépôt au #364) ;
pour la révision du 2026-10-17, les arbitrages de la spec de l'atelier (révision du 2026-10-17),
du plan du démon, de la note d'architecture des
processus (« Suite donnée à la relecture (#133) ») et des études E8, E9 et E10, tenus hors de ce
dépôt ; la liaison (`4_Firmware/liaison/`) et ses tests ; pour la révision #154, l'étude E11 de
l'atelier (la tenue continue par décalage de vitesse) et son § 11, les arbitrages de l'architecte
(K1, 2026-10-17), tenus hors de ce dépôt ; pour la révision #328, l'étude E12 de l'atelier (le sync
et le goto de centrage dans la liaison), ses arbitrages par l'architecte et les réponses de l'humain
(§§ 11 et 11.1, P3·0, 2026-10-18), et l'arbitrage de l'architecte du 2026-10-23 sur l'âge d'une
résolution, tenus hors de ce dépôt ; les tests de la fausse monture qui tiennent les faits qu'E12
suppose (#189 : `4_Firmware/fake-mount/tests/sync.rs`, `tests/sieve.rs`) ; pour la révision #202, la synthèse « le modèle de la boucle
fermée » de l'architecte (2026-10-18) et son annexe A, l'inventaire des primitives du port raquette,
tenues hors de ce dépôt ; pour la révision #329, les patchs `0004-tracking-offset-lease.patch` et
`0005-axes-snapshot.patch` de TeenAstro (son dépôt, `main` @ `4f3d30cb`, `upstream-patches/` ; ses
PR #68 et #63), appliqués à `dbf2e36` dans la copie de la fausse monture
(`4_Firmware/fake-mount/patches/`), et leur `TeenAstroMainUnit/Commands.md`

## 0. Lire ce contrat

Ce fichier est **un contrat, pas une documentation**. Il fixe ce que Cyclops envoie sur le fil, ce
que la monture répond, et ce que chaque échange change dans la monture. Les opérations que le
pointage demande à la liaison ne construisent que les trames décrites au § 3, et la voie de
l'utilisateur que celles de sa table (§ 13.1) ; le relais de la raquette n'en construit aucune (§ 0). La fausse monture des suites hôte est ce firmware même,
compilé sur l'hôte (§ 11) : les §§ 2 à 7 s'y vérifient, refus et pièges compris. Une affirmation de ce
fichier doit être vraie du firmware, pas seulement plausible.

**Citations.** Une citation `Fichier:ligne` renvoie au code du commit `dbf2e36` (1.6.12) cité en
tête. Il ne diffère de `efe66bd` (1.6.11) que par quatre fichiers de la carte : `FirmwareDef.h` (le
numéro de version, à la même ligne), `MountGuiding.cpp`, `MountGuiding.h` et `Timer.cpp` (H1, « Ce
que change 1.6.12 »). Une citation hors de ces trois derniers vaut pour les deux versions ; une
citation de `Timer.cpp` jusqu'à sa ligne 268 aussi.
- Sans préfixe, le fichier est sous `TeenAstroMainUnit/`, le firmware de la carte principale.
- `libraries/…` et `TeenAstroSHC/…` (la raquette) sont relatifs à la racine du dépôt amont. Les
  copies de ce dépôt sont sous `4_Firmware/fake-mount/upstream/` (la carte) et
  `4_Firmware/shc_cyclops_teenastro/upstream/` (la raquette et ses bibliothèques).
- `4_Firmware/…` renvoie au code de ce dépôt.
- **La copie patchée.** La carte cible est 1.6.12 plus les patchs 0004 et 0005 de TeenAstro
  (§ 3.4) : la fausse monture les applique à sa copie (`4_Firmware/fake-mount/patches/`, README
  « What makes it the board »). Les citations du § 3.4, et elles seules, renvoient à cette copie
  patchée, `4_Firmware/fake-mount/upstream/`. Ailleurs, une citation renvoie à `dbf2e36` nu : les
  patchs ne touchent que `Application.cpp`, `Command.h`, `Command_GX.cpp`, `Command_S.cpp`,
  `Command_SX.cpp`, `Commands.md`, `MainUnit.h`, `MountQueriesTracking.cpp`,
  `libraries/TeenAstroCommandDef/src/CommandReplyLength.h`, et créent `MountTrackingLease.cpp` et
  `.h` ; ils y ajoutent des lignes, et les numéros de `dbf2e36` dans ces fichiers sont, dans la
  copie, décalés d'autant au-delà de chaque ajout.
- La carte principale de la branche `Release_1.6_ESP32_clean` (commit `2eb03a2`) a le même code que
  `efe66bd` :
  `diff -rq` ne trouve aucune différence sur `TeenAstroMainUnit/` ni sur
  `libraries/TeenAstroCommandDef/`.

**Marques.**
- **Sans marque** : lu dans le code, à l'endroit cité.
- **[I]** : inféré de ce qui a été lu. Ce peut être faux, et le motif est donné.
- **[carte n]** : la lecture ne tranche pas. Le point n du § 10 dit l'essai qui le tranchera. Rien
  de ce qui porte cette marque n'est un fait.
- **[test `nom`]** : observé en faisant tourner le firmware du commit cité sur la fausse monture
  (`4_Firmware/fake-mount/`), et tenu par le test `nom` de ses suites
  (`4_Firmware/fake-mount/tests/`), ou de celles de la liaison qui tournent contre elle
  (`4_Firmware/liaison/tests/`) pour ce que la liaison en fait ; **[banc `nom`]**, par le test `nom`
  du banc de la raquette portée à travers la liaison (`4_Firmware/shc_cyclops_teenastro/tests/
  liaison_tests.cpp`, job `CI / shc` ; *remplace « job `CI / indi-driver` » : le job a pris le nom
  de la raquette quand le driver INDI est sorti du dépôt, #364*). C'est le code lui-même qui l'a
  montré ; ce qui dépend du cœur Teensyduino ou du matériel, que la fausse monture ne reproduit pas,
  reste [carte n].
- **[proposition n]** : un comportement que la révision du 2026-10-17 (#127) proposait pour un cas
  que les règles arbitrées ne couvraient pas, ou qu'elles rendaient dangereux d'après le firmware.
  Le § 13.3 les liste, avec leur motif. **Toutes sont arbitrées par l'humain le 2026-10-17, et
  retenues telles qu'écrites** : elles font règle, et le code les tient. La marque reste, pour qu'on
  retrouve leur motif.

**La dégradation.** `7_Docs/degradation-sync-teenastro.md` fixe la politique de Cyclops quand le sync,
OPM ou la liaison tournent mal. Les compléments que son § 9 apportait au contrat, points 1 à 13, sont
reportés ici, à l'endroit qu'ils corrigent : le contrat fait foi sur eux. **Sa précondition P6**
(« suivi actif ») est retirée de la dégradation depuis sa révision du 2026-10-15, par arbitrage de
l'humain : le recalage d'OPM synchronise une monture dont le suivi est arrêté au démarrage
(§§ 4.7, 6.8). Sa ligne y reste, pour que P7 à P11 gardent leur numéro.

**Sources secondaires.** Le contrat est parti d'une étude et de rapports d'analyse du firmware, sa
révision pour OPM de deux notes de conception et d'une revue, et sa révision pour la liaison du démon
de la spec de l'atelier, du plan du démon et des études E8 et E9, tenus hors de ce dépôt. Aucune de
leurs affirmations n'est reprise sans avoir été relue dans le code du commit cité. Là où le code les
contredit, le désaccord est au § 12, avec ce que la source affirmait : ce dépôt se lit sans elles.
Les arbitrages qu'elles portent sont cités comme tels (« arbitrage de l'humain », « de
l'architecte »), avec leur date.

**La liaison du démon.** Cyclops est fait de **processus isolés** : chacun possède une ressource ou
un état, publie ce qu'il sait et n'attend personne [arbitrage de l'humain, 2026-10-17 ; note
d'architecture des processus de l'atelier]. **La liaison est le processus qui tient le port
raquette** : `cyclops-liaison` (`4_Firmware/liaison/`, #142), seul écrivain de `Serial1` (H2), sur
n'importe quel flux d'octets (l'UART du Pi, un pseudo-terminal, une socket), ses délais propres à
l'UART tenus pour des paramètres. Elle publie l'état de la monture, la session et l'heure sur sa
socket locale, dont le contrat est `7_Docs/contrat-socket-liaison.md`. Il n'y a plus de module
Cyclops client INDI : il ne sera pas écrit. Partout où ce contrat dit « Cyclops » d'un échange sur le
fil (§§ 2, 4, 6), c'est la liaison qui échange. **La divergence ouverte par la révision du
2026-10-16 est refermée** : les §§ 2, 4 et 6 se lisent tels qu'ils sont écrits, pour la liaison.
Elle a **trois sources** [arbitrage de l'architecte, 2026-10-17], que les parties du contrat ne lient
pas de la même façon :

| Source | Qui la demande | Ce qui la lie |
|---|---|---|
| **le pointage** | le processus du pointage (le sync, le goto de centrage, OPM, la tenue de cible), qui demande à la liaison des **opérations** nommées, jamais des trames [arbitrage de l'architecte, 2026-10-17, Q1 de la note d'architecture] : la liaison exécute chacune de sa première trame à sa dernière, sérialisée avec tout le reste, et rend son résultat ou un refus avec son motif ; un pointage qui disparaît au milieu ne laisse jamais le fil à moitié [test `a_client_gone_in_the_middle_leaves_the_line_whole`]. Les compositions du § 6 vivent dans la liaison, comme opérations | **l'ensemble fermé des §§ 3 et 8**, dont les gardes de la fin du § 8 ; les trames sous la forme canonique du § 4, que la liaison compose. **La garde « jamais `:A0,r<n>#` ni `:AB#` pour recaler » (§ 6.8) est une garde de la liaison**, portée par le nom de ses opérations : une opération porte son intention dans son nom (« recaler » n'est pas « construire »), et celle qui recale ne peut pas émettre ces trames. Les opérations de #142 sont des lectures de l'ensemble fermé ; celles du § 6 viennent avec les points 3 et 5 du plan, le décalage de vitesse du § 6.4 avec le ticket K4 (`mount.set_rate_offset`, `mount.cancel_rate_offset`, que demande la boucle, sous la même règle des opérations : décision 1 de l'architecte, 2026-10-23, #341), le sync et le goto de centrage des §§ 6.2 et 6.3 avec le point 3 (`mount.sync`, `mount.goto_target`, écrites avant leur code, #328) |
| **le relais de la raquette portée** | la raquette TeenAstro compilée pour le Pi, par le relais de la liaison (spec, § Frontière) | **les gardes du relais**, ci-dessous, reprises du relais de #82. Ses trames sont celles de la raquette, écrites comme elle les écrit : ni l'ensemble fermé ni les formes canoniques ne s'y appliquent. Ce que la liaison en lit, et ce que le démon en fait, est au § 13.2 |
| **la voie de l'utilisateur** | l'écran de Cyclops et le panneau du téléphone : une action de l'interface (étude E9, § 5.3), jamais une trame | **une table fermée action → trames** (§ 13.1), et les gardes du relais. Ses trames sont interdites au pointage (§ 8) ; réciproquement, le pointage n'emprunte jamais la voie |

*Remplace, ligne « le pointage », « le décalage de vitesse du § 6.4 avec le ticket K4
(`mount.set_rate_offset`, `mount.cancel_rate_offset`) » sans dire qui le demande : la boucle, dont
les opérations suivent la même règle que celles du pointage [décision 1 de l'architecte, 2026-10-23,
#341 ; `7_Docs/contrat-conduite.md` § 12, E7].*

Toutes trois passent par la même discipline d'échange (§ 2.5, D1 à D5), le même plafond de
27 octets (§ 2.1 ; § 8) et la même ouverture de session. Aucune trame d'une app planétarium ne passe
à la carte : le serveur LX200 de Cyclops, un autre processus, y répond lui-même (spec, § Périmètre).

**Les gardes du relais**, que la liaison reprend du relais de #82 pour la raquette et pour la voie
[arbitrage de l'architecte, spec § Frontière]. Les sources sont celles du code de #82, sous
`4_Firmware/indi_cyclops_teenastro/src/` au commit `8b1c9f1` : le driver est sorti du dépôt au #364,
ses lignes restent citées à ce commit. *Remplace « sous `4_Firmware/indi_cyclops_teenastro/src/`. » :
le code n'est plus dans l'arbre [#364].*

| Garde | Ce qu'elle fait | Source dans #82 | Source dans le firmware |
|---|---|---|---|
| **sérialisation** | une trame du relais ou de la voie passe entre deux séquences du pointage, jamais au milieu : une séquence tient le fil de sa première trame à sa dernière (D2). Elle passe entière : le relais assemble la trame de `:` à `#` et ne l'envoie qu'à son `#` ; un client qui se coupe en pleine trame n'en laisse rien sur le fil. Dans la liaison, les trames du relais passent par la file des opérations [test `deg_s60_trame_raquette_attend_la_fin_de_la_sequence`] [test `deg_s59_raquette_redemarre_trame_coupee`] | `wire.h:15-16, 186-198` ; `relay.cpp:128-171, 208` | § 2.1 : un début de trame attend le `#` suivant, quel qu'il soit (`CommandSerial.cpp:15-18, 49-57`) |
| **trames arrêtées** | `:SB…#`, répondu `0` sans être envoyé ; `:U#`, sans réponse ; toute trame de plus de 27 octets, sans réponse. Tout le reste passe, sans filtre, sauf la [proposition 3] [test `the_relay_stops_sb_u_and_frames_longer_than_27_bytes`] | `relay.cpp:187-206` | § 8 (`:SBn#`, `:U#`, plus de 27 octets) |
| **redémarrage de la carte** | après une trame qui redémarre la carte (`:$!#`, `:S!n#`, `:SXME,…#`, `:SXEE,…#`, `:SXOI,…#`, `:$$#`), la liaison vérifie que `:GVP#` répond ; sinon la session est perdue, rouverte (D5) quand la carte revient, et tout est relu [test `deg_s57_reglage_relaye_redemarre_la_carte`] | `driver.cpp:1172-1175, 791-797` | § 7, « faire redémarrer la carte » (`Command.cpp:123-124`) |
| **réglages** | après une trame de réglage, de site, d'heure, de parc ou de maison (`:S…`, `:W…`, `:g…`, `:h…`, `:T…`, `:$…`), la configuration et le site sont relus avant la publication suivante ; après une trame d'alignement ou de sync (`:A…`, `:C…`), et après celles qui touchent le modèle (`:S…`, `:W…`, `:g…`, `:h…`), le modèle aussi. Pour la liaison, « la configuration » est `:GXrg#`, `:GXrt#`, `:GXEO#`, le site `:Gtf#`, `:Ggf#`, le modèle `:GXAn#`, `:GXAr#`, `:GXAf#`, relus aussitôt après la trame [test `a_relayed_setting_is_read_again_before_the_next_publication`] [test `deg_s18_site_relaye_relu`] | `driver.cpp:1191-1199` | § 7 ; F3 de la dégradation (ce que `:GXAS#` ne montre pas) |
| **séance `:AA#`** | un `:AA#` relayé et répondu `1` **suspend les syncs du pointage**, jusqu'à ce que deux syncs relayés la ferment (octet 99 revenu à 0, modèle valide) ou qu'un `:AB#` ou un `:AC#` relayé la termine. La liaison la ferme à la relecture qui montre l'octet 99 revenu à 0 et le modèle valide après une référence prise ; un redémarrage de la carte la ferme aussi ; un redémarrage de la raquette, non [test `deg_s19_seance_aa_relayee_suspend_les_syncs`] [test `deg_s59_raquette_redemarre_seance_aa_ouverte`] | `driver.cpp:1176-1190, 856-861` | H8 (`Command_C.cpp:26-44` ; `Command_A.cpp:334-356`) |
| **réponse perdue** | une trame relayée dont la réponse attendue ne vient pas dans son délai : la séquence suivante de la liaison commence par `:GXAS#` ; elle compte parmi les échecs de suite qui perdent la session [test `a_lost_reply_makes_the_next_exchange_a_gxas`] [test `deg_s56_raquette_sans_reponse`] | `relay.cpp:227-231` | D4 |

Ces gardes ne voient que ce qui passe par la liaison : un client branché sur l'USB de la carte reste
invisible, sauf par ses effets (§ 7). La liaison en ajoute, proposées au § 13.3, marquées
[proposition n] et arbitrées par l'humain le 2026-10-17 : ce qu'elles couvrent, les gardes de #82 ne
le couvraient pas.

**Ce qui borne l'attente d'une trame relayée.** Une trame de la raquette attend la fin de la
séquence en cours. La raquette portée attend sa réponse 4 000 ms (`4_Firmware/shc_cyclops_teenastro/Makefile`) :
une séquence du pointage tient donc le fil moins longtemps, borne qu'écrit la dégradation
(`‹durée max séquence›`, § 3.2). Au-delà, la raquette compte un échec, et elle redémarre après plus
de quatre (`libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:755` ;
`TeenAstroSHC/SmartController.cpp:384-397`). Le test `relay_wait_at_board_speed` de la raquette
portée mesurait cette attente derrière le relais de #82, jusqu'à la sortie du driver (#364) ; c'est
d'elle que viennent les 4 000 ms (README de la raquette portée, « The line »). *Remplace « Le test
`relay_wait_at_board_speed` de la raquette portée mesure cette attente derrière le relais de #82. » :
seul le relais de la liaison reste [#364].* La liaison mesure et publie le temps qu'une
demande attend derrière le travail en cours sur le fil (étude E10 § 6.3, A7) [test
`the_wait_behind_the_line_is_measured_and_published`], et de même celui d'une trame de la raquette
derrière son relais (`relay.wait`, `7_Docs/contrat-socket-liaison.md` § 10.4). **Derrière le trafic
de la liaison de 1c** — son ouverture, ses relectures, ses opérations de lecture, sa ligne d'arrêt —
la plus longue attente est celle de l'ouverture (le `#` seul et ses 2 s, puis ses lectures), sous les
4 000 ms de la raquette portée [test `the_wait_of_the_handsets_frames_behind_the_liaison_is_measured`]
[banc `relay_wait_at_board_speed`] ; ses mesures sont au README de la raquette portée. Les séquences
du pointage l'allongeront [carte 17] ; la tenue, en plus, occupe le fil à chaque mise à jour, deux
poses et une relecture par seconde environ (§ 6.4) [carte 22].

**Une hypothèse fausse** (§ 1, § 6.1) fait taire le pointage, aux exceptions du § 6.1 près. Sous H1
fausse, la voie se tait aussi : rien de ce contrat ne vaut pour une autre version. Sous H4 à H6
fausses, la voie garde ses déplacements et ses vitesses (§ 13.1), qui n'en dépendent pas : moteurs
coupés (H4), la carte les ignore, et la relecture le dit. Le relais, lui, continue de passer les
trames de la raquette, comme celui de #82, qui les passait tant que la ligne était ouverte, session ou
non (`relay.cpp:208-210` au commit `8b1c9f1`) : sans Cyclops, la raquette les enverrait de même. Hors session, une trame de
la raquette passe entre deux ouvertures [test `deg_s55_raquette_derriere_une_monture_muette`].

**Le driver INDI.** Le driver INDI de TeenAstro (#82), le banc qui a prouvé le relais que la
liaison reprend, n'est plus tenu par ce contrat : aucune image ne le portait depuis #334, et il est
sorti du dépôt au #364 ; ce qui le liait est à ce paragraphe au commit `8b1c9f1`. *Remplace le
paragraphe « Le driver INDI », sa table « Partie du contrat | Pour le driver » et le paragraphe qui
la suivait (ce qui le liait, et que lui et la liaison ne tenaient jamais le fil ensemble) : le driver
est supprimé [#364].*

**Paramètres.** Une valeur notée `‹…›` est un paramètre de Cyclops. Le contrat fixe son existence et
ce qu'il borne ; sa valeur vient des essais sur carte. Une seule fait exception : `‹borne›` (§ 4.9),
qui borne aussi le tort d'un décalage de vitesse orphelin, a sa valeur fixée par arbitrage.

**Deux décalages, deux mots** [arbitrage de l'architecte, 2026-10-17, E11-13]. Le **décalage de
vitesse** est ce que posent `:SXRr` et `:SXRd` (§§ 4.9, 4.10, 6.4) : ρ et δ, relus aux octets 68 à
83. Le **décalage œil–tube** est l'écart entre la visée de la caméra et celle de l'oculaire, que
Cyclops tient lui-même et que la carte ne connaît pas (sa sync, l'action `offset.clear` du § 13.1).
Ce contrat écrit l'un ou l'autre en entier ; là où une révision antérieure écrivait « décalage » seul
(« Cyclops garde sa cible et son décalage œil–tube », §§ 13.2, 13.3), c'était le décalage œil–tube, et la
révision #154 l'écrit ainsi sans rien changer à la règle. Les opérations de la liaison qui posent et
annulent le décalage de vitesse s'appellent `mount.set_rate_offset` et `mount.cancel_rate_offset`,
jamais `offset.…`, le préfixe de l'interface pour le décalage œil–tube.

**L'étape du guidage** (la tenue continue de la cible par décalage de vitesse) [décision de
l'humain, 2026-10-17 : la tenue est continue, par décalage de vitesse, et remplace la politique
« recalage puis petit goto au-delà d'un seuil »]. Ce contrat en dit le fil : la séquence du
décalage de vitesse (§ 6.4), sa borne (§ 4.9), le goto de centrage du grand écart (§ 6.3) et ce qui
reste à mesurer sur carte (§ 10, `[carte 10]`, points 18 à 22). Sa politique — la loi de la tenue,
ses phases, ses dégradations — est à la dégradation (§ 5.11, S65 à S101). Les faits du firmware
qu'elle suppose sont marqués [test `nom`] par le ticket qui les tient (K3, #161) ; l'opération de la
liaison (K4, #163) est écrite, et la séquence du § 6.4 marquée de ses tests ; la tenue du pointage
(ticket K7) n'existe pas encore.

**Débit.** À 57 600 bauds en 8N1, un octet occupe 10 bits, soit environ 0,174 ms sur la ligne.

## 1. Hypothèses

Le contrat n'est vrai que sous ces hypothèses. Pour chacune, il dit comment Cyclops la vérifie sur
le fil, quand il le peut, et ce qui tombe si elle est fausse. H3 fait exception depuis #201 : le
type de monture est lu et publié, il n'est jamais faux et ne bloque rien ; ce qui n'est vérifié
qu'en alt-az y est dit comme une limite de vérification.

**H1 — Version du firmware.** La carte porte TeenAstro 1.6.11 ou 1.6.12 (`FirmwareDef.h:14`), au
code de l'un des deux commits cités en tête.
- *Vérification* : `:GVP#` répond `TeenAstro#` et `:GVN#` répond `1.6.11#` ou `1.6.12#` (§ 4.1). Une
  autre réponse tient la liaison hors session, sans autre trame [tests `deg_s12_version_autre`,
  `deg_s12_nom_autre`, `deg_s12_version_tronquee`, `h1_accepte_1_6_11_et_1_6_12_seulement`]. La
  fausse monture compile 1.6.12 ;
  les tests font répondre 1.6.11 à son `:GVN#` en réécrivant la réponse sur le fil. *Remplace « Le
  driver INDI tient la même garde [test `versions_h1` du driver]. » : le driver est sorti du dépôt
  [#364].*
- *Si elle est fausse* : rien de ce contrat ne vaut, pas même la disposition de `:GXAS#`. Cyclops
  n'émet alors aucune commande hors de `:GVP#` et `:GVN#`. Le relais, lui, passe encore les trames
  de la raquette, que la raquette enverrait de même sans Cyclops (§ 0, « Une hypothèse fausse »).
- *Limite* : la réponse identifie un numéro de version, pas un binaire. Un binaire construit d'un
  autre code sous le même numéro passerait la vérification.
- *La carte cible* est 1.6.12 plus les patchs 0004 et 0005 (§ 3.4) [architecte, 2026-10-23]. Ils ne
  touchent pas `FirmwareDef.h` : une carte patchée répond `1.6.12#` comme une carte de série, et H1
  ne les distingue pas. [I] Sur une carte de série, `:GXDS#` et `:GXRL#` répondent `#` seul (le
  `default` de `Command_GX_Debug` et de `Command_GX_Rates`, `Command_GX.cpp:543-545, 676-678` à
  `dbf2e36`), et `:SXRL,<ms>#` ne répond rien (le `default` de `Command_SX_Rates`,
  `Command_SX.cpp:342-344` à `dbf2e36`) : c'est par là qu'une carte sans les patchs se
  reconnaîtrait. La fausse monture n'a
  qu'une configuration, patchée : la variante de série viendra avec le ticket de la liaison qui en
  aura l'usage [architecte, 2026-10-23].
- *Ce que change 1.6.12.* Le commit `dbf2e36` (2026-10-16, « fix for lost of ticks during
  recentering ») suit directement `efe66bd`. Il ne change aucune trame, aucune réponse, aucun octet
  de `:GXAS#`, aucune garde de la carte : ce que dit ce contrat vaut pour les deux versions, sauf
  l'endroit où avance la consigne d'un axe pendant un guidage.
  - En 1.6.11, pour le guidage ST4, le guidage « boutons » (`:Me#`, `:Mw#`, `:Mn#`, `:Ms#`,
    `GuidingRecenter`) et la vitesse d'axe (`:M1…#`, `:M2…#`, `GuidingAtRate`), la **boucle
    principale** avançait la consigne, une fois par tic sidéral qu'elle voyait passer
    (`MountGuiding.cpp:123-174` et `TelTimer.hpp:155-166` à `efe66bd`, appelés par
    `Application.cpp:184-192`). Un tic que la boucle manquait était perdu : retenue, elle laissait
    l'axe rattraper sa consigne et s'arrêter.
  - En 1.6.12, l'**interruption sidérale** l'avance à chaque tic, hors goto, moteurs actifs, sauf
    sur un axe qui traverse son jeu (`Timer.cpp:287-306`). Pour ces trois guidages, la boucle ne
    garde que l'arrêt sur erreur de monture du ST4 et de la vitesse d'axe (`MountGuiding.cpp:109-122`) ;
    [I] jusqu'au tour de boucle qui voit l'erreur, l'interruption avance encore la consigne, là où
    1.6.11 ne l'avançait plus.
  - Le guidage par impulsions (`:Mg…#`) est inchangé : son avance était déjà dans l'interruption
    (`Timer.cpp:272-286`), son décompte reste dans la boucle (`MountGuiding.cpp:33-107`). Les arrêts
    (`:Q<d>#`, `:Q#`) aussi : l'axe freine, et le guidage revient à « aucun » dans l'interruption
    quand les deux axes sont au repos (`Timer.cpp:309-312`), comme en 1.6.11.
  - Pour Cyclops : un déplacement à la main ou à vitesse d'axe, le sien (§ 13.1) comme celui de la
    raquette relayée ou d'un autre client, avance d'autant que dure le guidage, même quand un
    autre client retient la boucle (§ 2.2) [test
    `a_hand_move_advances_its_target_in_the_interrupt_while_the_loop_is_held`]. Sur 1.6.11, la
    même retenue l'arrêtait (−384 pas en 3 s, pour −13 184 sans retenue). Les tests de la liaison,
    du driver INDI (sorti du dépôt depuis, #364) et de la raquette sont passés sur 1.6.12 sans
    autre changement que la version qu'ils lisent (#205).

**H2 — Le port.** Cyclops est le seul appareil branché sur `Serial1`, le port raquette, ouvert à
57 600 bauds (`Application.cpp:160-161`). La raquette n'y est donc pas branchée. Les autres clients
passent par l'USB (`Serial`, `Application.cpp:158-159`). La carte n'écoute que ces deux canaux
(`Command.cpp:57-67`, hors build d'émulateur).
- Le format 8N1 est celui que prend `Serial1.begin(57600)` sans second argument [I : le cœur
  Teensyduino, qui le fixe, n'est pas dans le dépôt]. Un `:GVP#` qui répond le confirme.
- La raquette portée sur le Pi n'est pas branchée sur `Serial1` : ses trames passent par le relais
  de la liaison (§ 0). Vu de la carte, elles viennent de `Serial1`, comme celles du pointage.
  **Au repli** (`7_Docs/contrat-superviseur.md` § 7), quand la liaison ne tient plus, la raquette
  portée prend `Serial1` seule, en `--serial`, comme une raquette TeenAstro d'origine, et la liaison
  n'y revient qu'au redémarrage du Pi : il n'y a toujours qu'un écrivain sur le port, la liaison ou
  la raquette, jamais les deux — le superviseur ne démarre l'une qu'une fois l'autre morte et
  récoltée. Ce qui y est dit de la liaison ne vaut alors plus : c'est le firmware de la raquette qui
  dialogue, tel qu'en amont.

**H3 — Le type de monture, lu et publié.** Cyclops lit le type de monture et le publie ; **il ne
bloque rien**, quel qu'il soit [H, 2026-10-18 : « EQ plus tard » — ce qui n'est pas codé
maintenant n'est pas interdit dans le code ; #201]. Le contrat est vérifié sur une monture alt-az ou
fourche alt-az ; un autre type ne fait refuser aucune écriture et ne met pas le pointage en Lecture
seule.
- *Lecture* : `:GXAS#`, octet 1, bits 4 à 6 (`Command_GX.cpp:100-106`) : 0 indéfini, 1 allemande,
  2 fourche, 3 alt-az, 4 fourche alt-az. La liaison le publie à chaque lecture, avec son nom et ce
  qui n'y est pas vérifié (`7_Docs/contrat-socket-liaison.md` § 3.1, `mount_type`) ; H3 y est
  `holds` dès qu'il est lu [test `deg_s14_monture_allemande_publiee_sans_refus`].
- *Ce qui en dépend* : en alt-az, la compensation de suivi porte sur les deux axes, et c'est
  forcé au démarrage (`EEPROM.cpp:246-249`). `:T1#` et `:T2#` la refusent en alt-az
  (`Command_T.cpp:86-112`). `:SXRd` est donc toujours accepté en alt-az (§ 4.10). Les vitesses
  d'axe se calculent depuis le ciel (`MountQueriesTracking.cpp:174-175`). Hors alt-az, la
  compensation n'est pas forcée : elle est sur l'AD seule par défaut (`EEPROM.cpp:250-254`), et
  `:T1#` et `:T2#` la règlent ; sans les deux axes, `:SXRd` répond `0` (§ 4.10 ; dégradation, S72,
  `dec_not_compensated`) [test `deg_s72_sxrd_refuse_sur_equatoriale`] ; sur les deux axes, une pose
  passe et se relit comme en alt-az [test
  `pose_sur_allemande_compensee_sur_deux_axes_relue_comme_en_alt_az`].
- *Limite de vérification* : la sémantique des décalages de vitesse (§§ 4.9, 4.10, 6.4) et les
  séquences d'OPM qui supposent l'alt-az (la montée de 45° et son `:MA#`, § 6.5) sont **vérifiées
  en alt-az ; non vérifiées en équatoriale**. C'est une limite de vérification, pas un refus : rien
  n'est refusé pour elle, et la liaison la publie avec le type (`mount_type.unverified` :
  `rate_offset`, `opm`). Rien de propre à l'équatoriale n'est écrit : ni retournement au méridien,
  ni limites de méridien (#201).

**H4 — Moteurs actifs.** La monture est en mode motorisé.
- *Vérification* : `:GXAS#`, octet 5, bit 3 = 1 (`Command_GX.cpp:154`) [test
  `deg_s14_moteurs_coupes`, sur un paquet réécrit : la carte de la fausse monture, sans broches de
  codeurs, refuse `:SXME` (`Command_SX.cpp:531-547`)].
- *Si elle est fausse* : `:MS#` est refusé (§ 4.8), un décalage de vitesse n'a pas d'objet, et
  `:CM#` démarre un suivi qui émet des pas en géométrie de codeur (`Command_C.cpp:57` ;
  `MountQueriesTracking.cpp:425-435, 452-461`). Ce mode, le push-to, est hors du contrat.

**H5 — Réfraction du firmware désactivée.** Cyclops travaille sur des positions observées : la
réfraction du firmware doit être coupée là où elle touche ce que Cyclops lit et pose.
- *Vérification* : `:GXrg#` et `:GXrt#` répondent `n#` (§ 4.3) [test
  `deg_s15_refraction_a_l_ouverture`].
- `forGoto` gouverne le sync, le goto et l'AD/Dec rapportée (`MountGotoSync.cpp:115-122, 259-272,
  354-356`). `forTracking` gouverne les vitesses de suivi et la hauteur et l'azimut rapportés
  (`MountQueriesTracking.cpp:117-123` ; `MountGotoSync.cpp:274-284`).
- `forPole` n'est pas lu pour une monture alt-az : l'initialisation du pôle passe par la branche
  alt-az, qui ne le consulte pas (`EEPROM.cpp:331-345`). Cyclops ne le lit donc pas.
- Ces drapeaux sont en EEPROM, et un autre client peut les changer à tout moment
  (`Command_SX.cpp:199-228` ; `Refraction.hpp:20-39, 47-54`). Ils ne sont pas dans `:GXAS#` : on
  ne les connaît qu'en les relisant.

**H6 — Pas de recalage par codeurs.** Sinon, le firmware réécrit les compteurs d'axe d'après les
codeurs dès que la monture n'est ni en goto ni en guidage, suivi compris (`Application.cpp:194-204` ;
`MountQueriesTracking.cpp:401-410` ; `MountGotoSync.cpp:159-229`). Un sync vérifié par relecture
serait alors défait plus tard, sans aucune commande.
- *Vérification* : soit `:GXAS#` octet 5 bit 0 = 0 (codeurs désactivés) ; soit l'octet 5 bit 2 = 0
  (push-to arrêté) et `:GXEO#` répond `0#` (mode de recalage arrêté). Le mode effectif est le mode
  réglé si le push-to est arrêté, et le recalage permanent sinon (`MountQueriesTracking.cpp:404`)
  [test `deg_s16_mode_recalage_a_l_ouverture`].
- *Le motif, précisé.* [I] Le sync réécrit aussi les compteurs des codeurs
  (`MountGotoSync.cpp:105-113, 144-156`) : le recalage ne le défait pas tout de suite. Il ramène
  ensuite les axes sur les codeurs dès que l'écart dépasse sa tolérance, d'au moins une impulsion de
  codeur (`MountGotoSync.cpp:202-226`). Un sync ne tient donc qu'à la résolution des codeurs, et suit
  leur lecture s'ils divergent. H6 reste une hypothèse vérifiée.

**H7 — Heure et lieu.** TeenAstro tient l'heure et le lieu, posés par l'humain, par un autre client,
ou pour l'heure par le GNSS de la carte. Cyclops les lit (§§ 4.2, 5.3), les publie avec leur
origine (§ 6.5), et ne les écrit jamais. Il ne les propage pas au Pi : l'horloge du Pi n'a qu'un
propriétaire, chrony, et la liaison ne la règle pas [décision de l'architecte, 2026-10-19, #310].
- La carte se met à l'heure du GNSS seule, une fois après son démarrage, si elle est à la maison et
  que son GNSS a un fix valide (`Command_GNSS.cpp:28-57`). Le lieu ne se prend au GNSS que par
  `:gs#`, que Cyclops n'émet pas (§ 8).
- *Vérification* : rien sur le fil ne dit que l'heure ou le lieu sont justes. Les drapeaux GNSS de
  `:GXAS#` (octet 3 bits 0-4) disent ce qu'en voit la carte, **seulement tant qu'elle est à la maison
  ou parquée** : elle cesse de lire le GNSS dès qu'elle en sort (`Command_GNSS.cpp:33`), et ses
  drapeaux 1 à 4 tombent quand le dernier fix a plus de 2 s (`Command_GNSS.cpp:8, 71-81` ;
  `Command_GX.cpp:133-143`) ; le bit 0, lui, reste [test
  `point_12_a_gnss_fix_sets_the_clock_once_at_home_and_its_flags_fall_away_from_home`]. Ils se
  lisent donc avant tout mouvement (§ 6.5).
- La carte cherche son GNSS **une fois**, à la fin de son démarrage : le bit 0 dit qu'un récepteur
  parlait alors (`Application.cpp:125-130`). Un GNSS branché après n'est ni lu ni signalé avant le
  démarrage suivant [test
  `point_12_a_receiver_that_appears_after_the_start_is_not_read_until_the_next_start`].
- Le drapeau « lieu synchronisé » (bit 3) part à 0, ne se recalcule que sur des fix frais, et tombe
  dès que l'altitude du GNSS s'écarte de plus de 30 m de l'altitude enregistrée
  (`Command_GNSS.cpp:135-163`). Il ne dit pas que la base a bougé.
- *Ce que disent les drapeaux*, lus à la maison ou parqué : bit 0, la carte a un GNSS
  (`Command_GX.cpp:134`) ; bit 1, un fix valide, heure, date, position et altitude de moins de 2 s
  (`Command_GNSS.cpp:59-81`) ; bit 2, l'horloge de la carte à moins de 5 s de l'heure du GNSS,
  comparée toutes les 2 s sur une heure fraîche (`Command_GNSS.cpp:88-104`). L'heure de la carte
  vient de l'horloge temps réel du Teensy (`TelTimer.hpp:85-92`) ; ce qu'elle vaut à la mise sous
  tension, sans GNSS, dépend du matériel [carte 16]. La fausse monture joue les deux cas, l'horloge
  gardée à travers la coupure (son hypothèse par défaut) ou perdue au profit d'une heure choisie, et
  la mise à l'heure GNSS qui suit, une fois, à la maison [test
  `point_13_the_clock_after_a_power_cut_is_kept_or_lost_as_the_test_sets_it`].
- *Au démarrage de la liaison*, hors d'OPM. L'ouverture (D5, étape 3) lit `:GXAS#`, `:Gtf#` et
  `:Ggf#` : la date et l'heure UTC (octets 6 à 11), le temps sidéral (octets 44 à 51), l'état de parc
  et « à la maison » (octet 0 bits 4 à 6), les drapeaux GNSS (octet 3 bits 0 à 4) et le lieu. La
  liaison publie alors la date, l'heure et le lieu, comme au § 5.3, avec leur origine, et l'écart de
  l'horloge du Pi à l'heure de la carte (`7_Docs/contrat-socket-liaison.md`, « L'heure ») :
  - **heure du GNSS** si la lecture, faite à la maison ou parqué, montre les bits 0, 1 et 2 à 1 [test
    `deg_s63_fix_a_la_maison_heure_etablie`] ;
  - **heure réglée à la main** si la liaison a relayé, depuis le dernier démarrage de la carte, une
    mise à l'heure acceptée : `:SL…#` ou `:SXT0…#` pour l'heure, `:SC…#` ou `:SXT1…#` pour la date,
    répondues `1`, ou `:gt#` ou `:gs#` répondu `1` (`Command_S.cpp:62-74, 160-172` ;
    `Command_SX.cpp:483-524` ; `Command_GNSS.cpp:175-210`) ; la raquette les envoie par son menu
    « Date et heure » (`TeenAstroSHC/Settings_TimeSite.cpp:15-65, 136-177`) [proposition 1]. Le relais
    (1c) le dit à la liaison par le point d'entrée qu'elle définit (contrat de la socket, « L'heure »)
    [test `entree_du_reglage_a_la_main_pour_1c`], et le relais classe les trames relayées [test
    `deg_s63_reglage_a_la_main_relaye`] ;
  - **heure de la carte, non établie**, sinon [proposition 1] [test
    `deg_s63_sans_fix_heure_non_etablie`].

  L'ouverture se refait après toute perte de session (D5) : un redémarrage de la carte (§ 7) fait
  relire l'heure, et oublier l'origine établie avant [test
  `deg_s57_alimentation_coupee_carte_redemarree`]. Tant que la carte reste à la maison ou parquée,
  la liaison relit les drapeaux à chaque `:GXAS#` : quand la carte se met elle-même à l'heure du
  GNSS, une fois après son démarrage (`Command_GNSS.cpp:40-55`), le bit 2 monte, et la liaison
  publie l'heure, d'origine GNSS. **Le lieu** n'a pas d'état « absent » sur le
  fil : `:Gtf#` et `:Ggf#` rendent toujours le lieu enregistré (`Command_G.cpp:147-153, 245-249`).
  La liaison le publie tel quel ; le drapeau « lieu synchronisé » n'est pas une condition (spec de
  l'atelier, H4 [arbitrage de l'humain, 2026-10-15]).
- *Sans fix, sans GNSS, ou sans heure établie.* La spec de l'atelier (H4) veut qu'on attende le fix,
  ou un réglage à la main, avant OPM [arbitrage de l'humain, 2026-10-15]. Tant que l'heure n'est ni
  du GNSS ni réglée à la main, **le pointage refuse ce qui en dépend** (points 3 et 5 du plan) : OPM,
  le sync, le goto de centrage, la sync du décalage œil–tube, avec le motif `no_time_site` de
  l'interface ; il le dit à l'écran et au panneau. **La liaison ne refuse rien pour cette raison** :
  elle publie l'heure, son origine et si elle est établie, et continue ses lectures, le relais de la
  raquette, la voie de l'utilisateur. Elle publie quand même l'heure de la carte, marquée non
  établie [proposition 1] ; elle ne la propage pas au Pi, dont le journal est daté sur
  `CLOCK_BOOTTIME` [décision de l'architecte, 2026-10-19, #310]. **Elle n'écrit jamais l'heure ni le lieu** : ni du
  pointage, ni de la voie de ses actions du § 13.1 ; seuls la raquette, par son menu, ou un client
  sur l'USB les écrivent. La table de la partie TeenAstro du panneau, qui proposera l'heure du
  téléphone quand le GNSS ne l'a pas donnée (étude E9, § 3.3), viendra avec la webapp (§ 13.1).
- *Hors de la maison et du parc*, les drapeaux 1 à 4 sont à 0 et le bit 0 reste (ci-dessus) : ils ne
  disent ni un fix ni son absence. Une carte qui en sort sans s'être mise à l'heure le fera en y
  revenant, si le fix est là [tests
  `point_12_a_board_that_left_home_without_a_fix_sets_its_clock_once_back_home`,
  `deg_s63_sortie_de_la_maison_sans_fix`]. Une liaison qui (re)démarre sur une carte sortie de la
  maison ne peut pas établir l'heure par le GNSS ; ce qu'elle en fait est la [proposition 2] [test
  `deg_s63_demon_redemarre_hors_de_la_maison`].

**H8 — Pas de séance d'alignement par sync ouverte.** Aucun autre client n'a laissé ouverte une
séance `:AA#`. Rien sur le fil ne l'expose (`Command_GX.cpp:82-259` ne lit pas
`autoAlignmentBySync`). On ne la détecte qu'après coup, par son effet sur un sync (§ 6.2).
- Une séance par étoiles de Cyclops ne la ferme pas : `:A0,r<n>#` ne touche pas
  `autoAlignmentBySync`, seul `:AB#` l'efface (`Command_A.cpp:133-178, 354`).
- Une séance `:AA#` ouverte **par la raquette portée** passe par le relais de la liaison : la liaison
  voit la trame et sa réponse, et suspend les syncs du pointage jusqu'à sa fin (§ 0, garde « séance
  `:AA#` »). H8 ne reste une hypothèse que pour un client branché sur l'USB.

**H9 — Attente d'arrivée.** Après un goto, la carte attend `slewSettleDuration` secondes avant de
déclarer le goto fini. Cette durée vient de l'EEPROM, de 0 à 20 s (`EEPROM.cpp:275-281`). Cyclops
juge la fin d'un goto sur l'état relu, attente comprise (§ 4.8). Cette hypothèse est informative :
rien n'en dépend si Cyclops suit la règle.

**H10 — La maison est au-dessus de l'altitude minimale.** À la maison sous l'altitude minimale, le
contrôle d'altitude lève son erreur à chaque centième de seconde sidérale, et la sécurité qui le suit
resynchronise la monture sur la maison, ce qui remet à zéro la cible en AD/Dec **et** la cible en
hauteur-azimut (`MountQueriesTracking.cpp:327-331, 386-398` ; `MountParkHomeController.cpp:281-290`).
- *Ce qui en dépend* : toute cible posée à la maison (§ 4.5) [test
  `a_target_posed_at_home_below_the_minimum_altitude_is_wiped`], et la montée du § 6.5, qui part de
  la maison. Sa cible en hauteur-azimut est remise à 0/0 dans les 10 ms qui suivent sa pose : un
  `:MA#` envoyé après vise 0/0 et répond `1`, sous l'horizon [test
  `h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused`]. [I] Un `:MA#` qui part avant
  l'effacement répond `0` et monte : le goto efface « à la maison » (`MountGotoSync.cpp:418`), et la
  sécurité cesse de resynchroniser. L'issue dépend de l'instant.
- *Vérification* : l'altitude minimale n'est pas dans le jeu fermé. La chute se voit à ses effets,
  quand elle a lieu : une cible relue à 0/0 au lieu de la valeur posée, un `:MA#` refusé par `1`.
- *Si elle est fausse* : rien de ce que Cyclops pose à la maison ne tient, et la montée réussit ou
  échoue selon l'instant de son `:MA#`.
- *La règle générale* (reportée du § 9 de la dégradation, point 11). La sécurité de la carte ne
  traite pas que l'altitude minimale : à chaque tour de boucle, **une monture à la maison qui porte
  n'importe quelle erreur** est resynchronisée sur la maison, et **une monture parquée qui en porte
  une** l'est de même (`MountQueriesTracking.cpp:327-336`). Avant de resynchroniser, la carte
  **efface de l'EEPROM** la maison enregistrée, à la maison (`unsetHome`, qui revient à la maison par
  défaut : `MountParkHomeController.cpp:245-249, 309-334`), ou le parc enregistré, parquée
  (`unsetPark` : `MountParkHomeController.cpp:52-59`) [tests
  `h10_the_safety_erases_a_saved_home_that_carries_an_error`,
  `h10_the_safety_erases_a_saved_park_that_carries_an_error`]. Une position de parc sous l'altitude
  minimale est donc perdue 10 s après la mise sous tension, quand la grâce du démarrage finit
  (`Mount.cpp:75` ; `Application.cpp:206-213`) : la monture se croit à la maison, le tube au parc, et
  le parc n'est plus enregistré [test
  `h10_a_park_under_the_minimum_altitude_is_lost_when_the_grace_of_power_on_ends`].

## 2. Le fil et la discipline d'échange

### 2.1 Ce que fait la carte d'une trame

- **Forme.** Une trame est `:` + corps + `#`. Elle fait **27 octets au plus**, `:` et `#` compris
  (`CommandConstants.h:14-19` ; `CommandSerial.cpp:41-57`). La plus longue trame de Cyclops en
  fait 23 (§ 3).
- **Octets ignorés.** L'espace (0x20), CR et LF sont ignorés partout. L'octet ACK (0x06) est
  ignoré dans une trame, mais **seul en début de tampon, il forme à lui seul une commande**, à
  laquelle la carte répond le type de monture (`CommandSerial.cpp:34-41` ; `Command_ACK.cpp:9-28`).
  Cyclops n'émet jamais 0x06.
- **Octets avant `:`.** Ils restent dans le tampon. Au `#` suivant, la trame entière est rejetée
  sans réponse, parce qu'elle ne commence pas par `:` (`CommandSerial.cpp:49-57`). Si ces octets
  commencent eux-mêmes par `:`, le tout est exécuté comme une seule trame.
- **Remise à zéro du tampon.** Seul un `#` vide le tampon, en exécutant ou en rejetant ce qu'il
  contient (`CommandSerial.cpp:15-18, 49-57, 64-71`). Un début de trame resté sans `#` attend le
  prochain `#`, quel qu'il soit, et les octets qui arrivent entre-temps s'y ajoutent.
- **Au-delà de 27 octets**, la carte écrit un octet hors de son tampon de trame (`m_command[28]`,
  `CommandSerial.cpp:42-46` ; `Command.h:39-40`). [I] Par l'ordre des déclarations, cet octet est
  l'index du tampon (`Command.h:38-40`), remis à 0. Une trame de 28 octets serait alors rejetée à
  son `#`, et la suite d'une trame plus longue serait lue comme le début d'une nouvelle trame. L'effet
  dépend de la disposition mémoire [carte 8]. Cyclops n'en envoie jamais.
- **Pas de contrôle de fin de trame.** Les analyseurs testent les premières lettres sans vérifier
  qu'il n'y a rien après. Par exemple, `:CMxyz#` est un sync (`Command_C.cpp:10-12` ne teste que
  `command[1]`). Un octet parasite ajouté à une trame ne la fait donc pas forcément rejeter.
- **Une lettre changée fait une autre commande.** La carte aiguille sur les premières lettres
  (`Command.cpp:93-113`, puis `command[1]`, puis `command[2..]` pour `:GX…` et `:SX…`). Un octet
  changé en route sur une lettre de commande d'une trame de Cyclops en fait une autre commande de la
  carte, qui peut écrire l'EEPROM, lancer un mouvement ou changer l'état de la monture, et dont la
  réponse peut être celle que Cyclops attendait. Le crible de la fausse monture change chaque octet
  de la partie commande des onze lectures du jeu fermé que la liaison envoie et des trames d'écriture
  du décalage de vitesse, du sync et du goto de centrage (les lectures du § 3.1 et les trames du
  § 3.4 y entreront avec l'opération qui les envoie), en chacune des 252 autres valeurs, et relève ce que la
  carte en fait [test `r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`] ;
  sa liste est au README de la fausse monture (« What a frame of Cyclops changed by one byte
  becomes »). Les trames d'OPM n'y sont pas encore (point 5). Ce qui touche le sync et le goto de
  centrage est aux §§ 4.5 à 4.8 ; ce que Cyclops en fait est le résidu R15 de la dégradation.

### 2.2 Ce que fait la carte d'un canal

- **Une trame par tour de boucle**, tous canaux confondus (`Command.cpp:54-70`).
- **`Serial1` passe avant l'USB**, mais seulement s'il a une trame prête quand le tour commence
  (`Command.cpp:63-64` ; `CommandSerial.cpp:64-66`).
- **Une trame prête bloque la lecture de son canal** jusqu'à ce que le répartiteur la prenne
  (`CommandSerial.cpp:30`). Les octets suivants attendent dans le tampon de réception de l'UART,
  dont la taille est fixée par le cœur Teensyduino, absent du dépôt [carte 2].
- **La boucle peut être bloquée par un autre client.** Une commande focuser, d'où qu'elle vienne,
  la bloque jusqu'à 500 ms (`Command_Focuser.cpp:86-121`). Un `:GXAS#` la bloque au moins 20 ms si
  un focuser est détecté (`Command_GX.cpp:201-207`). Le délai d'une réponse à Cyclops ne dépend
  donc pas que de Cyclops.

### 2.3 Ce que la carte écrit

- **Une réponse part sur le canal d'origine seulement** (`Command.cpp:115-122` ;
  `CommandSerial.cpp:73-76`), **et seulement si elle n'est pas vide** (`Command.cpp:115`).
  L'absence de réponse est un résultat réel, pas une panne.
- **Longueur naturelle.** Le bourrage des réponses est inactif. La fonction reçoit la commande
  sans son `:` (`CommandSerial.cpp:52`), et la table rend −1 pour toute commande qui ne commence pas
  par `:` (`Command.cpp:116, 166-181` ; `libraries/TeenAstroCommandDef/src/CommandReplyLength.h:13`).
  Les réponses arrivent donc sans espaces de tête.
- **La carte ne parle jamais la première sur `Serial1`** : elle n'y écrit qu'en réponse à une
  commande reçue. `:SBn#` n'y fait pas exception, mais c'est la seule commande qui répond deux fois :
  elle écrit `1` à l'ancien débit, change de débit, puis envoie sa réponse `1` au nouveau
  (`Command_S.cpp:46-59`). Cyclops ne l'envoie jamais (§ 8).
- **Redémarrage de la carte.** La carte ferme `Serial1` (`TeenAstroMainUnit.cpp:32-45`), puis le
  rouvre à la fin de son démarrage (`Application.cpp:156-163`). Ce qui passe sur la ligne entre les
  deux [carte 5], et la durée du démarrage [carte 6], ne sont pas établis.

### 2.4 Où finit une réponse

Chaque commande du § 3 a une forme de réponse connue d'avance. Il y en a trois :
- **aucune réponse** ;
- **un seul caractère**, sans `#` ;
- **des caractères jusqu'au `#` inclus**, d'une longueur maximale connue.

Pour la troisième forme, Cyclops lit jusqu'au `#` ou jusqu'à la longueur maximale plus un. Au-delà,
la réponse est invalide. `:CM#` a deux formes possibles, `N/A#` ou rien (§ 4.7) ; `:A<k>#` aussi,
`1` ou rien (§ 4.14). La réponse de `:A<n>#`, qui clôt une séance, ne part qu'après l'ajustement
(§ 4.14) : son délai est le sien.

### 2.5 La discipline de Cyclops

**D1 — Un échange à la fois.**
1. Avant chaque envoi, Cyclops attend `‹silence›` sans aucun octet reçu, puis vide son tampon de
   réception. Un octet ainsi vidé est **inattendu**. Il est journalisé et déclenche D4 [test
   `deg_s06_octets_orphelins`].
2. Cyclops écrit la trame entière d'un seul appel d'écriture.
3. Il lit la réponse de la forme attendue, ou attend `‹délai(commande)›`. Il n'envoie rien d'autre
   avant.

**D2 — Aucun envoi groupé.** Le contrat n'en autorise aucun, pour deux raisons tirées du code :
- **Pas d'atomicité.** La carte ne prend une trame qu'une fois son `#` reçu
  (`CommandSerial.cpp:29-61`), et chaque octet met 0,174 ms à arriver. Une trame USB complète
  pendant que la trame suivante de Cyclops est encore sur la ligne est servie entre les deux. La
  priorité de `Serial1` ne vaut que pour une trame déjà prête (`Command.cpp:63-64`).
- **L'échec d'une trame ne se voit qu'après les suivantes.** Par exemple, dans
  `:SrL…#:SdL…#:CM#`, si `:SrL` est perdue (un octet corrompu fait rejeter la trame, § 2.1), le
  sync est fait sur l'ancienne cible.

**D3 — Les délais.** `‹délai(commande)›` est un paramètre par commande, fixé par les mesures
[carte 1].
- *Point de départ* : la raquette, sur ce même port et pour `:SrL`, `:SdL`, `:CM#` et `:GXAS#`,
  attend 30 ms, et 80 ms pour `:GXAS#`. Pour une réponse terminée par `#`, son délai repart à
  chaque octet reçu (`libraries/TeenAstroLX200io/src/LX200Client.h:28-29` ;
  `libraries/TeenAstroLX200io/src/LX200Client.cpp:96-127`).
- **Un délai expiré n'est pas un refus.** Un autre client peut bloquer la boucle (§ 2.2). Le seul
  refus sans réponse du jeu fermé est celui de `:CM#`, et il se tranche par relecture (§ 4.7) [test
  `deg_s04_reponse_tardive_lecture`].

**D4 — Après un délai expiré, une réponse invalide ou un octet inattendu.**
- L'état de l'échange est inconnu : une réponse en retard peut encore arriver.
- L'échange suivant est un `:GXAS#`, après `‹silence›`. Sa réponse se valide d'elle-même
  (longueur exacte, alphabet, somme de contrôle, § 5.2) : un octet égaré la rend invalide au lieu
  de la faire mal lire [tests `deg_s07_gxas_somme_fausse`, `deg_s13_ligne_bruitee`]. `‹N échecs›`
  échanges ratés de suite, pollués compris, les octets vidés au silence étant imputés à l'échange
  précédent, perdent la session [test `deg_s02_muette_en_session`] [test
  `ligne_qui_pollue_chaque_reponse_perd_la_session`].
- **Une commande d'écriture n'est jamais renvoyée** avant qu'un `:GXAS#` valide ait montré si elle
  a pris effet. Un `:MS#` renvoyé pendant le goto qu'il a lancé est un goto sur un goto (§ 4.8).

**D5 — Ouverture de session.** À la connexion, et après toute perte de session, quelle qu'en soit la
cause (redémarrage de Cyclops ou de la carte, câble débranché, monture muette) :
1. Cyclops envoie un `#` seul, sans attendre de réponse. Il attend `‹délai max›`, le plus long des
   `‹délai(commande)›`, puis `‹silence›`, et vide son tampon. Ce qu'il reçoit là est la réponse du
   résidu que le `#` vient d'exécuter (§ 2.6) : il le journalise et le classe. N'attendre que
   `‹silence›` mêlerait une réponse lente à celle de `:GVP#`.
2. Il envoie `:GVP#` puis `:GVN#` (H1).
3. Il lit ce qui vérifie les hypothèses : `:GXrg#`, `:GXrt#`, `:GXEO#` (H5, H6), puis `:GXAS#` (H3,
   H4, H6), puis le lieu (`:Gtf#`, `:Ggf#`) [tests `the_liaison_opens_its_session_and_reads_the_mount`,
   `deg_s56_reouverture_relit_tout`].

Avant chaque séquence du sync (§ 6.2, et donc le recalage d'OPM, § 6.8), la liaison refait les
étapes 2 et 3 sans le `#` seul : c'est l'étape 0 de l'opération `mount.sync`, qui lit ce que lit
l'opération `mount.check` (`7_Docs/contrat-socket-liaison.md` §§ 4.1, 4.6). Le pointage
n'appelle donc pas `mount.check` avant de demander un sync : la séquence entière, de sa première
trame à sa dernière, est à la liaison [arbitrage de l'architecte, 2026-10-17, Q1 ; étude E12
§ 10.3]. Un redémarrage de la carte qu'elle n'aurait pas vu est rattrapé là, et ce que `:GXAS#` ne
montre pas (réfraction, recalage, lieu) est relu au moment où il compte.

Le `#` seul ferme ce que le tampon de la carte contient. Des octets sans `:` y sont rejetés sans
réponse (`CommandSerial.cpp:49-57`), et `:GVP#` arrive ensuite sur un tampon vide. Sur un tampon
vide, le `#` seul ne fait rien (`CommandSerial.cpp:50` : `m_bufferPtr > 1` est faux). Le cas où le
tampon contient un début de trame est au § 2.6.

### 2.6 Le résidu d'une trame interrompue

Si le Pi perd l'alimentation au milieu d'une écriture, le début de la trame reste dans le tampon de
la carte. Il est exécuté au `#` suivant, celui de D5 comme celui de n'importe quelle trame. Cyclops
ne peut pas l'empêcher depuis le fil. Il peut le plus souvent savoir après coup que c'est arrivé : la
carte répond au résidu que le `#` exécute, sur le canal d'origine (`Command.cpp:115-118`), et D5
attend cette réponse. Restent invisibles les résidus qui ne répondent rien : un `:CM` refusé, les
formes d'alignement refusées sans réponse, `:A0,` et `:A0,r` (`Command_A.cpp:137-141`), un `:A3` hors
d'une séance par étoiles (`Command_A.cpp:251-257`), et les débuts sans commande du tableau (reporté
du § 9 de la dégradation, point 13). Avec les formes canoniques du § 4, les effets possibles sont les
suivants :

| Début resté dans le tampon | Exécuté comme | Effet |
|---|---|---|
| `:SrL` suivi de chiffres | `:SrL<valeur tronquée>#` | cible en AD remplacée par la valeur tronquée (§ 4.5) |
| `:SrL` ou `:SdL` seul | valeur vide | lue comme 0 et **acceptée** : cible à 0 (`Command_S.cpp:93-95, 242-244`) |
| `:SdL` suivi de chiffres | `:SdL<valeur tronquée>#` | cible en Dec remplacée par la valeur tronquée |
| `:SXRr,` ou `:SXRd,` suivi de 0 à 15 chiffres hexadécimaux | lecture de repli par `strtod` | 0, grâce à la forme canonique du § 4.9 : décalage de vitesse remis à zéro |
| `:SXRr,` ou `:SXRd,` suivi des 16 chiffres, sans le `#` | la trame voulue | le décalage de vitesse voulu, posé en retard |
| `:SXRr` ou `:SXRd`, sans la virgule | valeur lue à `command[5]`, au-delà de la fin de la trame | **valeur indéterminée** : la carte lit le reste de la commande précédente, que `strcpy` laisse derrière le zéro final (`CommandSerial.cpp:67` ; `Command_SX.cpp:283, 307`) |
| `:CM` | `:CM#` | un sync en retard, sur la cible du moment |
| `:MS` | `:MS#` | un goto en retard, vers la cible du moment |
| `:MA` | `:MA#` | un goto en retard, vers la cible en hauteur-azimut du moment (§ 4.12) |
| `:Sz` ou `:Sa` suivi d'une valeur tronquée | une valeur d'une autre longueur | refusée par `0` : la valeur doit faire 9 caractères, ou 6 en basse précision (`libraries/TeenAstroCommandDef/src/CommandCodec.cpp:142-163`). En basse précision, la troncature à `DDD*MM` ou `sDD*MM` est acceptée, et vaut la même valeur, puisque les secondes canoniques sont nulles (§ 4.11) |
| `:A0,r<n>` | `:A0,r<n>#` | la séance voulue, ouverte en retard : modèle effacé, EEPROM comprise (§ 4.13) |
| `:A0` | `:A0#` | **une séance classique à deux étoiles** : modèle effacé, EEPROM comprise, cible à 0/0, monture synchronisée sur la maison, suivi démarré ; elle répond `1` (`Command_A.cpp:133-177`) |
| `:A0,` ou `:A0,r` | une forme refusée | rien (`Command_A.cpp:60-70, 137-156`) |
| `:A<k>` | `:A<k>#` | l'étoile k enregistrée en retard, contre la cible du moment ; hors séance, une étoile ajoutée au modèle (§ 4.14) ; `:A3` hors d'une séance par étoiles est refusé, sans réponse (`Command_A.cpp:251-257`) |
| `:AB`, `:AW` | `:AB#`, `:AW#` | l'abandon ou l'enregistrement, en retard (§§ 4.15, 4.16) |
| `:C`, `:M`, `:S`, `:SX`, `:SXR`, `:A` | aucune commande | rien (`Command_C.cpp:10-12` ; `Command_M.cpp:303-305` ; `Command_S.cpp:342-344` ; `Command_SX.cpp:342-344, 906` ; `Command_A.cpp:362-364`) |
| début d'une lecture | une lecture tronquée | une réponse (`#` ou une valeur), que le vidage de D1 absorbe |

Le comportement de Cyclops dans ce cas relève de l'inventaire des situations de dégradation, pas de
ce contrat. La liaison publie la réponse au `#` seul et sa classe (dégradation F6, S10) [tests
`deg_s10_residu_cm_rejoue`, `deg_s10_residu_srl_tronque`, `deg_s10_residu_lecture`,
`deg_s10_residu_ma_rejoue`, `deg_s10_residu_alignement`]. Ce que le contrat établit : après une ouverture de session, Cyclops ne peut pas tenir
pour connu l'état de ce qu'il avait posé avant. Pour le décalage de vitesse, la liaison le sait
quand même en partie : la marque « en vol » et la signature de δ (§ 6.4) lui disent, à l'ouverture,
qu'un décalage relu est le sien, et elle l'annule (dégradation, S80, S81, S85, S86).

Le relais de la liaison n'ajoute aucun résidu : il n'envoie une trame de la raquette ou de la voie
qu'entière, à son `#` (§ 0, garde « sérialisation »). Seule une coupure du Pi en pleine écriture,
quelle que soit la source de la trame, en laisse un.

## 3. L'ensemble fermé des commandes

Cet ensemble lie le pointage de la liaison du démon (§ 0, « La liaison du démon ») ; ni le relais de
la raquette ni la voie de l'utilisateur n'y entrent, et leurs trames ne s'y ajoutent pas. *Remplace
« Pour le driver INDI, la table de son plan le remplace (§ 0, « Le driver INDI »). » : le driver
est sorti du dépôt [#364].*

Le pointage n'émet que ces vingt-quatre trames, sous la forme canonique décrite au § 4, les lectures
de la boucle et de la mise en service du § 3.1, sous la forme qu'il écrit, les trois trames des
patchs 0004 et 0005 du § 3.4, sur la carte qui les porte, plus l'octet `#` seul de l'ouverture de
session (D5), qui n'est pas une commande. `:A<k>#` compte pour une trame, de k = 1 à
k = 7.

**Ce qui écrit l'EEPROM.** Une seule trame **enregistre** : `:AW#`, le modèle d'alignement
(§ 4.16). Deux **effacent** le modèle enregistré : `:A0,r<n>#` et `:AB#` (§§ 4.13, 4.15). Aucune
autre n'écrit l'EEPROM, et aucune ne change un réglage de la monture ; les lectures du § 3.1 non plus
[test `each_read_answers_its_form_and_changes_nothing_on_the_board`], ni les trois trames du § 3.4
[tests `sxrl_arms_from_500_to_60000_ms_refuses_the_rest_and_sxrl_0_disarms_restoring_nothing`,
`gxds_changes_nothing_on_the_board`]. [I] `:A0,r<n>#` passe aussi
par une mise à jour de l'état de parc, qui ne change rien sur une monture non parquée (§ 4.13).

| Trame (forme canonique) | Long. max | Réponse | Refus, vu sur le fil | Source |
|---|---|---|---|---|
| `:GVP#` | 5 | `TeenAstro#` | — | `Command_G.cpp:250-256` ; `FirmwareDef.h:15` |
| `:GVN#` | 5 | `1.6.11#` ou `1.6.12#` (H1) | — | `Command_G.cpp:250-255` ; `FirmwareDef.h:14` |
| `:GXAS#` | 6 | 136 caractères base64 + `#` | — | `Command_GX.cpp:82-259, 1050-1052` |
| `:Gtf#` | 5 | `sDD*MM:SS#` (10) | — | `Command_G.cpp:245-249` |
| `:Ggf#` | 5 | `sDDD*MM:SS#` (11) | — | `Command_G.cpp:147-153` |
| `:GXrg#` | 6 | `y#` ou `n#` | — | `Command_GX.cpp:597-606, 1061` |
| `:GXrt#` | 6 | `y#` ou `n#` | — | idem |
| `:GXEO#` | 6 | un chiffre de 0 à 7 + `#` | — | `Command_GX.cpp:426-429, 1058` |
| `:SrL<ra>#` | 18 | `1` ou `0` | `0` | `Command_S.cpp:233-260` |
| `:SdL<dec>#` | 18 | `1` ou `0` | `0` | `Command_S.cpp:84-107` |
| `:CM#` | 4 | `N/A#` ou rien | **rien** | `Command_C.cpp:9-57` |
| `:MS#` | 4 | un caractère, `'0'` + code | caractère autre que `0` | `Command_M.cpp:210-224` ; `MountGotoSync.cpp:354-421` |
| `:SXRr,<hex16>#` | 23 | `1` | aucun refus | `Command_SX.cpp:279-295` |
| `:SXRd,<hex16>#` | 23 | `1` ou `0` | `0`, jamais en alt-az | `Command_SX.cpp:303-323` |
| `:Sz<DDD*MM:00>#` | 13 | `1` ou `0` | `0` | `Command_S.cpp:334-341` ; `libraries/TeenAstroCommandDef/src/CommandCodec.cpp:132-213` |
| `:Sa<sDD*MM:00>#` | 13 | `1` ou `0` | `0` | `Command_S.cpp:31-38` ; idem |
| `:MA#` | 4 | un caractère, `'0'` + code | caractère autre que `0` | `Command_M.cpp:63-77` ; `MountGotoSync.cpp:364-421` |
| `:A0,r<n>#`, 4 ≤ n ≤ 7 | 7 | `1` | aucun sous la forme canonique ; une forme altérée : **rien** | `Command_A.cpp:57-78, 133-178` |
| `:A<k>#`, 1 ≤ k ≤ 7 | 4 | `1` ou rien | **rien**, pour `:A3#` hors d'une séance par étoiles seulement | `Command_A.cpp:228-313` |
| `:AB#` | 4 | `1` | aucun refus | `Command_A.cpp:345-356` |
| `:AW#` | 4 | `1` | aucun refus | `Command_A.cpp:357-361` ; `EEPROM.cpp:395-424` |
| `:GXAn#` | 6 | un chiffre de 0 à 9 + `#` | — | `Command_GX.cpp:302-305, 1050-1052` |
| `:GXAr#` | 6 | un nombre `%f` + `#`, 14 caractères au plus | — | `Command_GX.cpp:298-301` |
| `:GXAf#` | 6 | trois caractères parmi `C`/`-`, `P`/`-`, `I`/`-`, + `#` | — | `Command_GX.cpp:331-340` |

Les besoins couverts :
- **identifier la monture** : `:GVP#`, `:GVN#` ;
- **lire l'état** (position, cible, suivi, goto, guidage, décalages de vitesse, parc, erreur, séance
  d'alignement, modèle valide), **l'heure** et **l'environnement** des hypothèses : `:GXAS#` (§ 5) ;
- **le lieu** : `:Gtf#`, `:Ggf#` ;
- **la date, l'heure et le lieu à publier**, avec ce qu'en dit le GNSS de la carte :
  `:GXAS#` octets 3 et 6 à 11, `:Gtf#`, `:Ggf#` (H7, § 5.3) ;
- **la réfraction du firmware** : `:GXrg#`, `:GXrt#` ;
- **le recalage par codeurs** (H6) : `:GXEO#` ;
- **poser une cible**, puis **restaurer celle d'un autre client** : `:SrL`, `:SdL` ;
- **faire un sync**, dont le **recalage d'OPM**, hors séance : `:CM#` (§§ 4.7, 6.8) ;
- **lancer un goto de centrage** : `:MS#` ;
- **monter de 45° depuis l'horizontale, ou viser un point de la séance, en hauteur-azimut, sans
  dépendre de la précision globale `:U#`** : `:Sz`, `:Sa`, `:MA#` (§§ 4.11, 4.12) ;
- **construire le modèle d'alignement** : `:A0,r<n>#`, puis `:A1#` à `:A<n>#` ; **l'abandonner** :
  `:AB#` ; **l'enregistrer** : `:AW#` (§§ 4.13 à 4.16) ;
- **juger le modèle avant de l'enregistrer** : `:GXAS#` (octet 1 bit 3, octet 100), `:GXAn#`,
  `:GXAr#`, `:GXAf#` (§ 4.17) ;
- **poser un décalage de vitesse dans le repère du ciel**, la tenue continue de la cible, et
  **l'annuler** : `:SXRr`, `:SXRd`, relus dans `:GXAS#` (§ 6.4) ;
- **l'angle moteur, la consigne, les vitesses d'axe et le temps de la carte**, pour la boucle
  fermée ; **la configuration moteur et le matériel**, pour la mise en service ; **le modèle** et
  **la dérive enregistrée**, pour les juger : les lectures du § 3.1 ;
- **l'angle moteur des deux axes et leur consigne, en une lecture, datés par le quartz de la carte** :
  `:GXDS#` ; **un bail tenu par la carte sur le décalage de vitesse**, qui le défait même si Cyclops
  se tait : `:SXRL,<ms>#`, relu par `:GXRL#` — sur la carte cible, 1.6.12 plus les patchs 0004 et
  0005 (§ 3.4).

**Ce qui n'est pas retenu, alors que c'est inoffensif**, avec le motif :
- `:GXRr#` et `:GXRd#` : ils rendent les mêmes valeurs que `:GXAS#`, octets 68 à 83
  (`Command_GX.cpp:181-182, 644-675`) ;
- `:GrL#`, `:GdL#`, `:GRL#`, `:GDL#` : ils rendent la cible et la position en `%+08.5f`, donc au
  1e-5 degré, là où `:GXAS#` les rend en `double` (`Command_G.cpp:86-110, 118-129, 201-214`) ;
- `:GXrp#` : sans objet en alt-az (H5) ;
- `:GVD#` : la date de compilation n'est demandée par aucune hypothèse ;
- `:GXAb#` : la répartition des étoiles retenues de part et d'autre du pôle
  (`Command_GX.cpp:323-330`) : du diagnostic ;
- `:GXDP6#`, `:GXDP7#`, `:GXDR7#` à `:GXDRB#` : les intervalles de pas et l'état du guidage de l'axe 2
  (`Command_GX.cpp:481-485, 506-507`), que la boucle n'emploie pas ;
- `:AE#` : l'écart d'angle du modèle à deux étoiles (`Command_A.cpp:327-333`), sans objet pour
  l'ajustement à six paramètres.

### 3.1 Les lectures de la boucle et de la mise en service

**Pourquoi** [arbitrage de l'humain, 2026-10-18 ; synthèse « le modèle de la boucle fermée » de
l'architecte, 2026-10-18, §§ 1, 3, 4 et 6, tenue hors de ce dépôt]. La boucle fermée entre le ciel et
le moteur indexe l'erreur périodique sur l'angle moteur, prévoit l'écrêtage des vitesses d'axe à ±16
et gèle son apprentissage pendant une traversée du jeu : il lui faut l'angle moteur, la consigne et
les vitesses d'axe. La mise en service lit la configuration moteur et le type de driver : l'humain
exige des drivers TMC et le micropas à 1/256. Toutes ces grandeurs se lisent déjà sur le port
raquette de 1.6.11 et de 1.6.12, sans patch. Elles entrent dans l'ensemble fermé sur les faits que
tiennent les tests de `4_Firmware/fake-mount/tests/loop_reads.rs` (#202).

**Ce qui n'entre pas avec elles.**
- **Aucune écriture** : ni `:SXMM`, ni `:SXAc`, `:SXAp`, `:SXAi`, ni aucune autre. Elles viendront avec
  leurs opérations ; jusque-là, le § 8 les exclut.
- **La liaison n'en envoie que trois** : `:GVb#`, `:GVB#` et `:GXCS#`, entrées dans
  `4_Firmware/liaison/src/frame.rs` avec la lecture de la mise en service (#363, #370) ; de `:GXCS#`
  elle tire les micropas de la mise en service et publie la configuration des moteurs, ses octets 0
  à 31 (`7_Docs/contrat-socket-liaison.md` § 3.1, l'état `configuration`). Chacune des autres
  entrera avec l'opération qui l'emploie (la tenue) ; aujourd'hui, la liaison ne les envoie pas, ni
  `:GXMMR#` ni `:GXMMD#`, dont `:GXCS#` porte les valeurs (fait 7).
  *Remplace « **Pas encore la liaison** : chacune de ces lectures entrera dans
  `4_Firmware/liaison/src/frame.rs` avec l'opération qui l'emploie (la mise en service, la tenue).
  Aujourd'hui, la liaison ne les envoie pas. » : la lecture de la mise en service les envoie
  (#363), et lit la configuration par `:GXCS#` seul (#370).*
- **`:GXDW#`, `:GXDW2#`, `:GXDW4#`** : ils remettent un compteur à zéro (§ 8).

**Ce qui vaut pour toutes.**
- **Le canal.** Aucune ne teste son canal : elles répondent de même sur `Serial1` et sur l'USB
  (`Command.cpp:63-64` ; § 2.2) [test `gvb_answers_axisdriver_3_and_gvb_the_board_240_the_fake_mount_is_built_with`].
- **Aucun effet**, sauf celui que la colonne écrit. Lues sur `Serial1` dix fois par seconde pendant
  4 s, à travers une inversion des deux axes et la traversée de leur jeu, elles laissent l'EEPROM,
  chaque pas des moteurs à son instant, `:GXAS#` et leurs propres réponses tels qu'ils sont sur une
  carte qui ne les a pas reçues ; la forme de chaque réponse est celle de la colonne
  [test `each_read_answers_its_form_and_changes_nothing_on_the_board`]. Aucune n'écrit l'EEPROM.
  `:GXCS#` lit l'EEPROM à ses octets 52 à 55 (la vitesse maximale, la vitesse par défaut, le temps
  de stabilisation) et 60 à 67 (les limites des axes), et la RAM à tous les autres : ses octets 0 à
  31, les deux moteurs, sont ceux qui tournent (`gxcsPackAxis`, `Command_GX.cpp:993-1006`), et un
  réglage qui n'écrit que l'EEPROM — `:SXMm`, le mode silencieux, `Command_SX.cpp:703-717` — ne s'y
  voit qu'après un redémarrage de la carte (`Axis.hpp:423`). Les autres lisent la RAM.
  *Remplace « Aucune n'écrit l'EEPROM : `:GXCS#` la lit, les autres lisent la RAM. » : `:GXCS#` ne
  lit l'EEPROM qu'à ses octets 52-55 et 60-67 (`Command_GX.cpp:1028-1038`), ce que la configuration
  publiée par la liaison suppose (#370).*
- **Le refus** est `#` seul (`Command.cpp:146-148`), pour une lettre d'axe ou un chiffre qui n'est pas
  celui du tableau. Sous sa forme du tableau, seule `:GXAo,<n>#` répond `#` seul : pour une étoile
  que l'ajustement n'a pas retenue.
- **Le micropas** est le pas du driver au micropas configuré. Un tour d'axe en compte
  `réduction / 1000 × pas par tour × 2^micropas` (`MountQueriesTracking.cpp:417-418`) : 5 760 000
  avec les valeurs de la carte vierge (1 800 000, 200, 4 ; `EEPROM.cpp:677-695`), soit 0,225″ ;
  92 160 000 au 1/256, soit 0,014″.
- **Le sidéral d'axe** : la vitesse 1 fait un tour d'axe par jour sidéral. **Le tick sidéral** vaut
  0,01 seconde sidérale : la consigne avance de `fstep` à chaque tick (`Timer.cpp:261-263` ;
  `MountQueriesTracking.cpp:346-357`).

| Trame (forme canonique) | Long. | Canal | Réponse | Ce qu'elle rend : unité, résolution | Effet de bord | Source |
|---|---|---|---|---|---|---|
| `:GXDP0#`, `:GXDP1#` | 7 | les deux | `%ld#`, un entier signé | `pos` de l'axe 1, de l'axe 2 : la position comptée de l'axe, en micropas, au micropas | aucun ; lue sous `cli()` | `Command_GX.cpp:496-497` ; `Axis.hpp:14` |
| `:GXDP2#`, `:GXDP3#` | 7 | les deux | `%ld#` | `target`, la consigne de l'axe : un `double` (`Axis.hpp:16`), **tronqué vers zéro** par l'affectation à un `long` ; au micropas | aucun | `Command_GX.cpp:498-499` |
| `:GXDP4#`, `:GXDP5#` | 7 | les deux | `%ld#` | `deltaTarget = (long)target − pos`, l'écart de l'axe à sa consigne, en micropas | **réécrit `deltaTarget`**, que l'interruption de pas réécrit elle-même avant chaque pas (`Timer.cpp:326, 365`) : aucun effet ne se voit [test `each_read_answers_its_form_and_changes_nothing_on_the_board`] | `Command_GX.cpp:500-505` ; `Axis.hpp:33-38` |
| `:GXDB0#`, `:GXDB1#` | 7 | les deux | `0#` ou `1#` | `backlash_correcting` : 1 pendant une traversée du jeu de l'axe | aucun | `Command_GX.cpp:462-463` ; `Axis.hpp:181-211` |
| `:GXDB2#`, `:GXDB3#` | 7 | les deux | `%d#`, de 0 au jeu en micropas | `backlash_movedSteps`, la position de l'axe dans son jeu, en micropas ; le jeu entier vaut ⌊jeu en ″ × micropas par ″⌋ (`Axis.hpp:212-217`), 1 333 pour 300″ à 16 micropas | aucun | `Command_GX.cpp:464-465` |
| `:GXDR1#`, `:GXDR2#` | 7 | les deux | `%f#`, six décimales | `RequestedTrackingRate`, la vitesse d'axe demandée, en sidéral d'axe, à 1e-6 ; **écrêtée à ±16, et ne se lit que là** (§ 4.9) | aucun | `Command_GX.cpp:475-476` ; `MountQueriesTracking.cpp:166-167` |
| `:GXDR3#`, `:GXDR4#` | 7 | les deux | `%f#` | `CurrentTrackingRate`, la vitesse appliquée : la demandée, copiée au dernier recalcul (§ 4.9) | aucun | `Command_GX.cpp:477-478` ; `MountAxes.cpp:23-31` |
| `:GXDR5#`, `:GXDR6#` | 7 | les deux | `%f#` | `fstep`, l'avance de la consigne par tick, en micropas, à 1e-6 : la vitesse appliquée × un tour d'axe / 8 640 000 | aucun | `Command_GX.cpp:479-480` ; `MountAxes.cpp:28-29` |
| `:GSL#` | 5 | les deux | `%+08.6f#` : `+`, l'heure, six décimales | le TSL de la carte, en heures sidérales, de 0 à 24, à 1e-6 h (3,6 ms) : le tick, 1/360 000 h, s'y résout | aucun | `Command_G.cpp:215-222` ; `TelTimer.hpp:125-132` |
| `:Gf#` | 4 | les deux | un entier + `#` (`dtostrf`, sans décimale) | `siderealClockSpeed` : la période que la carte demande à sa base de temps pour une seconde sidérale, en µs, arrondie au µs ; le tick en est le centième (`Timer.cpp:5, 36-41`). 997 270 pour le nominal 997 269,5625 (`Mount.cpp:66`) | aucun | `Command_G.cpp:134-142` |
| `:GXDW1#` | 7 | les deux | `%ld#` | `m_missedTicks` : les ticks que la boucle n'a pas vus un à un, cumulés depuis le démarrage | aucun | `Command_GX.cpp:520-523` ; `TelTimer.hpp:135-154` |
| `:GXDW3#` | 7 | les deux | `%ld#` | `m_peakGap` : le plus grand nombre de ticks vus en un tour de boucle | aucun | `Command_GX.cpp:529-532` ; idem |
| `:GXCS#` | 6 | les deux | 120 caractères base64 + `#` : 90 octets, l'octet 89 le XOR des octets 0 à 88 | la configuration d'un bloc. Octets 0 à 15 pour le moteur 1, 16 à 31 pour le moteur 2 : la réduction × 1000 (`u32`), les pas par tour (`u16`), **le jeu en secondes d'arc** (`u16`), **sa vitesse en × sidéral** (`u16`), les courants bas et haut en mA (`u16`), l'exposant des micropas (`u8`), les drapeaux (bit 0 sens, bit 1 silencieux). Puis les vitesses, les limites, les codeurs, la réfraction, l'index de monture (`Command_GX.cpp:879-921`, que corrige le constat 29) | aucun : lit l'EEPROM et la RAM | `Command_GX.cpp:946-1023` |
| `:GXMMR#`, `:GXMMD#` | 7 | les deux | `%u#` | l'exposant des micropas, de 1 à 8 (`EEPROM.cpp:599, 647`) : 2ⁿ micropas par pas, 4 pour 16, 8 pour 256 | aucun | `Command_GX.cpp:788-795` |
| `:GXMGR#`, `:GXMGD#` | 7 | les deux | `%lu#` | la réduction de l'axe, × 1000 | aucun | `Command_GX.cpp:772-779` |
| `:GXMSR#`, `:GXMSD#` | 7 | les deux | `%u#` | les pas par tour du moteur | aucun | `Command_GX.cpp:780-787` |
| `:GXMBR#`, `:GXMBD#` | 7 | les deux | `%d#` | le jeu configuré, en secondes d'arc d'axe, de 0 à 999 | aucun | `Command_GX.cpp:756-763` ; `EEPROM.cpp:549-560` |
| `:GXMbR#`, `:GXMbD#` | 7 | les deux | `%d#` | la vitesse de traversée du jeu, en × sidéral d'axe, de 16 à 64 | aucun | `Command_GX.cpp:764-771` ; `Command_SX.cpp:576` ; `Axis.hpp:218-221` |
| `:GVb#` | 5 | les deux | `%d#` | `AxisDriver`, le driver d'axe pour lequel le firmware est compilé : −1 aucun, 0 STEP/DIR, 1 TMC26X, 2 TMC2130, 3 TMC5160, 4 TMC2660 (`libraries/TeenAstroStepper/TeenAstroStepper.h:8-11` ; constat 31) | aucun | `Command_G.cpp:260` ; `Pins.TeenAstro.h:8-11, 53-56, 98-100, 142-144, 193-195` |
| `:GVB#` | 5 | les deux | `%d#` | `VERSION`, la carte pour laquelle il est compilé : 220, 230, 240, 250 ou 260 | aucun | `Command_G.cpp:259` ; `FirmwareDef.h:6-7` |
| `:GXA0#` à `:GXA8#` | 6 | les deux | `%f#` | T, de t11 à t33 ligne par ligne, relue par un `float` et imprimée à six décimales : 1e-6, ≈ 0,2″ ; la matrice courante, même en séance | aucun | `Command_GX.cpp:261-279` |
| `:GXAc#`, `:GXAp#`, `:GXAi#` | 6 | les deux | `%f#` ; `-0.000000#` possible | la tête, CH, NP, ID, en secondes d'arc, signes TPOINT (NP est l'opposé de la rotation interne), par un `float` ; une valeur écrite est bornée à ±5° (`Command_SX.cpp:87-89`) | aucun | `Command_GX.cpp:284-297` |
| `:GXAo,<n>#`, 1 ≤ n ≤ 9 | 8 | les deux | `%0.8f,%0.8f,%0.8f,%0.8f#` ; `#` seul pour une étoile non retenue | l'étoile n retenue : son azimut, sa hauteur géométrique, l'axe 1 direct, l'axe 2, en degrés, à 1e-8 | aucun | `Command_GX.cpp:306-322` |
| `:GXRe#`, `:GXRf#` | 6 | les deux | `%ld#` | les vitesses de dérive que `:SXRe` et `:SXRf` enregistrent, en 1e-4, de −50 000 à 50 000 : en AD, comme ρ (`:TT#` pose la vitesse en angle horaire à 1 − e/10 000), en Dec, comme δ (f/10 000) | aucun | `Command_GX.cpp:638-643` ; `Command_SX.cpp:324-341` ; `Command_T.cpp:53-58` |

**Les faits que tiennent les tests.**
1. **La forme et l'absence d'effet**, ci-dessus [test `each_read_answers_its_form_and_changes_nothing_on_the_board`].
2. **L'angle de l'arbre moteur vaut `pos + backlash_movedSteps`**, à une constante près : chaque pas
   du moteur avance l'un ou l'autre d'une unité, dans le sens du pas (`Axis.hpp:181-211`). Pendant une
   traversée du jeu, le moteur tourne du jeu entier sans que `pos` bouge ; à l'arrêt, l'égalité est
   exacte ; en mouvement, à un pas près, celui en cours
   [test `the_motor_shaft_turns_as_pos_plus_the_position_in_the_backlash`]. Deux écritures déplacent
   la position dans le jeu sans un pas : `:SXMB` et une impulsion de guidage qui inverse l'axe
   (constat 30)
   [test `a_backlash_write_or_a_reversing_guide_pulse_moves_the_backlash_position_without_a_step`].
3. **`pos` est réécrit sans mouvement par un sync.** Autour de `:CM#`, de `:hF#` (`syncAtHome`) et de
   `:A0,r4#`, qui synchronise sur la maison, `:GXDP0#` et `:GXDP1#` sautent, et la consigne avec eux,
   sans qu'aucun pas l'explique [test `a_sync_rewrites_pos_and_the_consigne_without_a_step`]. Un
   changement de micropas (`updateRatios`) remet `pos` à l'échelle, sans un pas non plus
   [test `a_sync_a_change_of_microsteps_and_a_reset_at_home_rewrite_pos_and_not_the_count`].
4. **L'écrêtage à ±16 se lit dans `:GXDR1#` et `:GXDR2#`, et seulement là** : `:GXAS#` relit ρ et δ
   tels que posés, sans erreur ni arrêt du suivi
   [test `near_the_zenith_an_axis_rate_is_clipped_at_16_in_silence`] (§ 10, point 19).
5. **`:GSL#` avance d'un tick à la fois**, et **`:Gf#` donne la période de ce tick** : 997 270 µs par
   seconde sidérale, soit 9 972,70 µs par tick. La fausse monture tient le tick à un nombre entier de
   cycles de bus du Teensy 3.2, 9 972,6875 µs (`4_Firmware/fake-mount/README.md`, « Time ») ; mesuré
   sur 1 000 s, c'est ce tick, à 1,3 ppm de ce que dit `:Gf#`
   [test `gsl_advances_one_tick_at_a_time_and_gf_gives_the_period_of_the_tick`]. `:GXDW1#` et
   `:GXDW3#` comptent les ticks qu'une boucle bloquée a manqués, et les lire ne les remet pas à zéro
   [test `gxdw1_and_gxdw3_count_the_missed_ticks_and_reading_them_resets_nothing`].
6. **`:GVb#` et `:GVB#` rendent les constantes de compilation.** La fausse monture compile le
   firmware tel qu'il vient : `VERSION` 240 (`FirmwareDef.h:6-7`), `AxisDriver` à son défaut pour
   cette carte, **3, le TMC5160** (`Pins.TeenAstro.h:96-100`) ; elle répond `3#` et `240#`, sur les
   deux ports, et de même après un redémarrage
   [test `gvb_answers_axisdriver_3_and_gvb_the_board_240_the_fake_mount_is_built_with`]. Ce que
   répond la carte de l'humain est [carte 24].
7. **`:GXCS#` porte la configuration des lectures une à une**, `:GXM{G,S,B,b,M}{R,D}#`, et le jeu y est
   en secondes d'arc, sa vitesse en × sidéral, comme dans ces lectures : 300″ font 1 333 micropas à
   16 micropas, traversés à 32 fois la cadence sidérale pour une vitesse de 32
   [test `gxcs_carries_the_backlash_in_arc_seconds_and_its_rate_in_times_sidereal_not_in_steps`].
8. **Le modèle.** Après une séance `:A0,r4#` close, `:GXA0#` à `:GXA8#` rendent une rotation, ses
   lignes orthonormées à 1e-5 ; `:GXAc#`, `:GXAp#`, `:GXAi#` la tête ; `:GXAo,<n>#` chaque étoile
   retenue, sa hauteur près de celle du point visé, et `#` seul au-delà de `:GXAn#` ou sous une autre
   forme [test `the_model_reads_give_t_to_six_decimals_the_head_and_each_retained_star`].
9. **La dérive enregistrée** se relit telle que `:SXRe` et `:SXRf` l'ont écrite, sans changer les
   vitesses d'axe [test `gxre_and_gxrf_read_back_the_stored_drift_and_change_no_rate`].

### 3.2 L'angle moteur que tient Cyclops

Cyclops tient, pour chaque axe, **un angle moteur continu**, en micropas : le compteur des pas de
l'arbre, débarrassé des réécritures de `pos` et de la position dans le jeu. Sans lui, la phase de
l'erreur périodique, qui s'indexe sur cet angle, sauterait à chaque sync. Il le calcule à partir des
lectures du § 3.1 et des syncs qu'il fait lui-même.

- **Ce qu'il lit.** L'angle de l'arbre vaut `pos + backlash_movedSteps` (§ 3.1, fait 2) : `:GXDP0#`
  plus `:GXDB2#` pour l'axe 1, `:GXDP1#` plus `:GXDB3#` pour l'axe 2
  [test `the_motor_shaft_turns_as_pos_plus_the_position_in_the_backlash`]. Ce sont deux échanges, sans
  lecture atomique : entre les deux, l'axe avance de sa vitesse pendant un échange, jusqu'à 64 fois le
  sidéral pendant une traversée du jeu [I].
- **Ce qui réécrit `pos` sans un pas** [test `a_sync_rewrites_pos_and_the_consigne_without_a_step`] :
  - les syncs, qui posent `pos` et la consigne aux angles de la position synchronisée
    (`MountAxes.cpp:82-104`) : `:CM#`, `:CS#`, `:CA#` (`Command_C.cpp:9-81`), et `:A<k>#` à la
    première étoile d'une séance et à une clôture dont l'ajustement échoue (`Command_A.cpp:115-119,
    262-264`) ;
  - la synchronisation sur la maison, `syncAtHome` (`MountParkHomeController.cpp:281-307`) : `:hF#`,
    `:A0,r<n>#`, `:AA#`, `:AC#`, `:W…#`, `:St…#` à la maison, `:gs#`, l'arrivée d'un retour à la
    maison, une erreur relevée à la maison ou au parc, le démarrage (`Command_h.cpp:14` ;
    `Command_A.cpp:165, 338` ; `Command_W.cpp:23` ; `Command_S.cpp:284` ; `Command_GNSS.cpp:188` ;
    `MountParkHomeController.cpp:276` ; `MountQueriesTracking.cpp:327-336` ;
    `Application.cpp:118-119`) ;
  - le recalage par codeurs, qui pose `pos` à l'angle du codeur (`MountGotoSync.cpp:159-226`, appelé
    de `MountQueriesTracking.cpp:401-410`) ;
  - `updateRatios`, qui remet `pos` à l'échelle : `:SXMG`, `:SXMS`, `:SXMM`, `:SXEP` sans moteurs,
    `:$X#` (`MountQueriesTracking.cpp:412-449`)
    [test `a_sync_a_change_of_microsteps_and_a_reset_at_home_rewrite_pos_and_not_the_count`].
- **Ce qui réécrit la position dans le jeu sans un pas** : `:SXMB` et `updateRatios` la remettent à 0
  (`Axis.hpp:212-217` ; `MountQueriesTracking.cpp:419-420, 430-431`) ; une impulsion de guidage
  (`:Mg…#`, ST4) qui inverse un axe la porte à l'autre bout (constat 30)
  [test `a_backlash_write_or_a_reversing_guide_pulse_moves_the_backlash_position_without_a_step`].
- **Ses propres syncs.** Dans le jeu fermé, `:CM#`, `:A0,r<n>#` et `:A<k>#` réécrivent `pos`. Autour
  de chacune, Cyclops lit l'angle juste avant et juste après, et ajoute le saut à sa constante,
  moins ce que la vitesse appliquée explique pendant l'intervalle (`:GXDR5#`, `:GXDR6#`, l'avance
  par tick).
- **Celles des autres** (un client sur l'USB, la raquette, la carte elle-même) ne se voient que par
  leur effet : un saut de `pos + backlash_movedSteps` que la vitesse d'axe n'explique pas. Comment la
  tenue le reconnaît, et ce qu'elle en fait, est à la tenue (ticket K7) et à la dégradation, pas à ce
  contrat.

### 3.3 Le coût sur le fil

À 57 600 bauds, un octet occupe 0,174 ms (§ 0, « Débit »). Une lecture tient le fil le temps de sa
trame, de la latence de la carte (un tour de boucle au moins, plus ce qui la bloque, § 2.2), et de sa
réponse (D1). Les longueurs de réponse ci-dessous sont les plus longues que permettent les domaines
du § 3.1, au 1/256 : ce sont les longueurs maximales que la lecture du § 2.4 attend. À 16 micropas,
les entiers ont un chiffre de moins.

| Lecture | Octets émis | Octets reçus, au plus | Sur la ligne, latence de la carte non comprise |
|---|---|---|---|
| `:GXDP0#` à `:GXDP5#` | 7 | 10 (± un demi-tour d'axe : `-46080000#`) | 3,0 ms |
| `:GXDB0#`, `:GXDB1#` | 7 | 2 | 1,6 ms |
| `:GXDB2#`, `:GXDB3#` | 7 | 6 (999″ : `71040#`) | 2,3 ms |
| `:GXDR1#` à `:GXDR4#` | 7 | 11 (`-16.000000#`) | 3,1 ms |
| `:GXDR5#`, `:GXDR6#` | 7 | 12 (`-170.666667#`) | 3,3 ms |
| `:GSL#` | 5 | 11 | 2,8 ms |
| `:Gf#` | 4 | 7 | 1,9 ms |
| `:GXDW1#`, `:GXDW3#` | 7 | 12 | 3,3 ms |
| `:GXCS#` | 6 | 121 | 22,0 ms |
| `:GXM…#`, une | 7 | 11 | 3,1 ms |
| `:GVb#`, `:GVB#` | 5 | 4 | 1,6 ms |
| `:GXA0#` à `:GXA8#` | 6 | 10 | 2,8 ms |
| `:GXAc#`, `:GXAp#`, `:GXAi#` | 6 | 14 (±5°, la borne d'une valeur écrite) | 3,5 ms |
| `:GXAo,<n>#` | 8 | 56 | 11,1 ms |
| `:GXRe#`, `:GXRf#` | 6 | 7 | 2,3 ms |

Ce qu'une cadence en fait [I] :
- **l'angle des deux axes**, `:GXDP0#`, `:GXDB2#`, `:GXDP1#`, `:GXDB3#` : 60 octets, 10,4 ms de ligne
  par lecture ; à 5 Hz, 52 ms par seconde, 5,2 % du fil, plus quatre latences de la carte par
  lecture ;
- **avec le temps de la carte**, `:GSL#` : 76 octets, 13,2 ms ; 6,6 % à 5 Hz, cinq latences ;
- **avec les vitesses appliquées**, `:GXDR3#`, `:GXDR4#` : 112 octets, 19,4 ms ; 9,7 % à 5 Hz, sept
  latences ;
- **la mise en service**, une fois : `:GVb#`, `:GVB#`, `:GXCS#`, 144 octets, 25,0 ms ; `:GXCS#` coûte
  moins que les dix lectures `:GXM…#`, 180 octets au plus ;
- **le modèle**, une fois par séance : 204 octets pour T et la tête, 35 ms, et 64 octets, 11 ms, par
  étoile.

La latence de la carte, ce que la tenue ajoute au fil et l'attente des trames de la raquette qui en
résulte se mesurent sur la carte [carte 23].

### 3.4 Le bail de la carte et l'instantané des axes : les patchs 0004 et 0005

**Pourquoi** [architecte, 2026-10-23]. **La carte cible de Cyclops est TeenAstro 1.6.12 (`dbf2e36`)
plus deux patchs d'ajout de TeenAstro**, proposés à l'amont par lui, qui ne touchent pas au cœur du
suivi : `0004-tracking-offset-lease.patch` (sa PR #68) et `0005-axes-snapshot.patch` (sa PR #63),
copiés à l'identique de son dépôt, `main` @ `4f3d30cb`, sous `4_Firmware/fake-mount/patches/`. La
fausse monture les exécute (§ 11) ; leur contrat amont est `TeenAstroMainUnit/Commands.md:223,
230-249, 270, 445-473` de la copie patchée, et le firmware y fait foi.
- **L'instantané** : l'angle moteur se lit au § 3.1 en deux échanges, `:GXDP<n>#` puis `:GXDB<n>#`,
  entre lesquels un pas peut passer, et sans date de la carte (§ 3.2). `:GXDS#` rend en une réponse
  `pos`, `backlash_movedSteps` et la consigne des deux axes, et le `micros()` de la carte.
- **Le bail** : celui du § 6.4, étape 4, est tenu par la liaison ; un Pi figé laisse le décalage de
  vitesse posé sans fin. Le bail de la carte rend les vitesses d'avant le décalage à son échéance,
  même si Cyclops se tait.

**Ce qui n'entre pas avec elles.**
- **Pas encore la liaison** : l'emploi du bail et de l'instantané par la liaison, et la façon dont
  elle reconnaît une carte sans les patchs (H1, « La carte cible »), sont au ticket qui les
  emploiera. Aujourd'hui, elle n'envoie aucune des trois trames, et le § 6.4 reste tel quel.
- **Le crible R15** (`4_Firmware/fake-mount/tests/sieve.rs`) garde son domaine : elles y entreront
  avec l'opération qui les émet. Il voit en revanche que `:GXAS#` changé en `:GXDS#` (position 3,
  `D`) est désormais une lecture sans effet, et non plus un refus.
- **Le PPS** (patch 0006 de TeenAstro), qui convertirait le `micros()` en UTC, n'est pas sur la carte
  cible : le `micros()` de `:GXDS#` n'est daté que par l'encadrement des horloges du Pi, entre l'envoi
  et le `#` (`Commands.md:249`).

| Trame (forme canonique) | Long. | Canal | Réponse | Ce qu'elle rend : unité, résolution | Effet de bord | Source |
|---|---|---|---|---|---|---|
| `:SXRL,<ms>#`, 500 ≤ ms ≤ 60 000 ; `:SXRL,0#` | 12 au plus (`:SXRL,60000#`) | les deux | `1` ; `0` pour un refus | **arme le bail** pour ms millisecondes de la carte (`millis()`), en chiffres décimaux seulement (un zéro de tête passe, `0500` vaut 500 ; l'espace est ignoré partout, § 2.1). Hors de 500 à 60 000, un signe, une lettre, un texte vide : `0`, et rien ne change, un bail armé non plus. `:SXRL,0#` (ou `00`) **désarme sans rien restaurer**, `1` | **à l'armement, fige** la vitesse en angle horaire, la vitesse en Dec et le mode de suivi en vigueur ; **ré-armer garde le premier instantané**, et prend le nouveau délai, le port et relance le compte (désarmer d'abord pour en prendre un neuf) ; **à l'échéance**, sans `:SXRr`, `:SXRh` ni `:SXRd` accepté, la boucle principale restaure l'instantané comme les trames de vitesse l'appliquent (`computeTrackingRate(true)` : les vitesses d'axe à l'instant), désarme et note l'échéance ; elle **ne démarre ni n'arrête le suivi** ; volatile : aucune EEPROM, un redémarrage désarme | `Command_SX.cpp:327-343` ; `MountTrackingLease.cpp:11-57` ; `Application.cpp:218` |
| `:GXRL#` | 6 | les deux | `A,MMMMM,P,E#`, 12 octets, chaque champ à sa largeur | A : `1` armé, `0` non ; MMMMM : les ms restantes, `%05lu`, `00000` sans bail ; P : le port qui a armé le bail courant ou le dernier, `S` raquette, `U` USB, `-` aucun depuis le démarrage (`W`, le Wi-Fi, n'existe que dans l'émulateur) ; E : `1` si le dernier bail a fini par échéance, `0` s'il a été désarmé ou annulé, ou si un bail est armé. Un `:SXRL,0#` ou une annulation sans bail armé ne change pas E. Ce qui suit `:GXRL` n'est pas lu : `:GXRLx#` est `:GXRL#` | aucun | `Command_GX.cpp:674-691` ; `MountTrackingLease.cpp:59-65` |
| `:GXDS#` | 6 | les deux | 56 chiffres hexadécimaux minuscules + `#` ; `#` seul si un octet suit `:GXDS` | sept champs de 8 chiffres, 32 bits, poids fort d'abord, complément à deux pour les signés : le `micros()` de la carte (u32, son quartz, depuis le démarrage, au µs ; reboucle tous les 2³² µs, 71,6 min : deux instantanés à moins de 2³¹ µs d'écart se déroulent par la différence en u32) ; puis pour l'axe 1, puis l'axe 2 : `pos` (s32, micropas), `backlash_movedSteps` (s32, micropas), `target` tronqué vers zéro (s32, micropas) — les champs de `:GXDP0#` à `:GXDP3#`, `:GXDB2#`, `:GXDB3#`, au même instant. **L'angle de l'arbre moteur vaut `pos + backlash_movedSteps`** (§ 3.1, fait 2) | aucun ; lus sous un seul `cli()`/`sei()`, `micros()` en dernier | `Command_GX.cpp:512-541` |

**Les annulations du bail** : tout ce qui change autrement les vitesses demandées ou le mode
annule le bail, **sans rien restaurer**, E à 0 : `setTrackingRate`, que passent `:T+#`, `:T-#` (par
`updateSideral`), `:TS#`, `:TL#`, `:TQ#`, `:TR#`, `:TT#`, et la remise à la vitesse par défaut quand
les rapports sont rechargés (`updateRatios`) : `:SXMG…`, `:SXMS…`, `:SXMM…`, `:$X#`
(`MountQueriesTracking.cpp:112-113, 263-269, 414-451` ; `Command_T.cpp:14-58`) ; et `:ST` avec une
vitesse (`Command_S.cpp:314`). `:SXEP…` annule aussi, mais seulement moteurs coupés
(`Command_SX.cpp:167-170`) : la carte 240, sans codeurs, a toujours ses moteurs (`Pins.TeenAstro.h:252` ;
`EEPROM.cpp:463-466`), et là `:SXEP` n'annule pas. **N'annulent pas** : `:Te#`, `:Td#`, `:ST0#`, le
recalcul périodique des vitesses d'axe, et, sur une équatoriale, `:T1#` et `:T2#`.

**Ce que coûte le fil** (§ 3.3) : `:GXDS#`, 6 octets émis et 57 reçus, 11,0 ms de ligne et une seule
latence de la carte, pour l'angle et la consigne des deux axes et la date, là où l'angle seul coûte
quatre lectures du § 3.1, 60 octets, 10,4 ms et quatre latences ; `:GXRL#`, 6 et 12, 3,1 ms ;
`:SXRL,60000#`, 12 et 1, 2,3 ms.

**Les faits que tiennent les tests.**
1. **Les bornes du bail.** Armer à 500 et à 60 000 ms répond `1` ; 499, 60 001, un signe, une
   lettre, un exposant, un texte vide, une valeur au-delà de 2³² répondent `0` et n'arment rien,
   ni ne touchent un bail armé ; `:SXRL,0#` désarme sans rien restaurer : un décalage posé sous le
   bail reste au-delà du délai ; aucune de ces trames n'écrit l'EEPROM
   [test `sxrl_arms_from_500_to_60000_ms_refuses_the_rest_and_sxrl_0_disarms_restoring_nothing`].
2. **L'échéance** tombe au délai après le dernier rafraîchissement, à la milliseconde : armé 3 ms
   avant, restauré 2 ms après. Elle rend, au bit près dans `:GXAS#` (octets 68 à 83, octet 0), les
   vitesses et le mode figés à l'armement : le sidéral et ρ = δ = 0, un décalage de Cyclops (mode 3),
   la vitesse solaire d'un autre client (`:TS#`, mode 1) ; les vitesses d'axe avec elles, à l'instant.
   Elle ne démarre pas un suivi arrêté, avant l'armement comme après, et n'arrête pas un suivi en
   cours [test `at_expiry_the_rates_and_the_mode_frozen_at_arming_come_back_and_tracking_is_left_as_it_is`].
3. **Le rafraîchissement.** Un `:SXRr`, un `:SXRh` ou un `:SXRd` accepté relance le compte, depuis
   la raquette comme depuis l'USB, sans changer le port de l'armement ; sur une équatoriale compensée
   sur l'AD seule (`:T1#`), un `:SXRd` refusé, `0`, ne le relance pas : l'échéance tombe au délai
   après le `:SXRr` précédent
   [test `an_accepted_sxrr_sxrh_or_sxrd_from_either_port_refreshes_the_lease_a_refused_sxrd_does_not`].
4. **Le ré-armement** garde le premier instantané : un décalage posé entre les deux armements ne
   revient pas, ce qui était en vigueur au premier, si ; il prend le nouveau délai et le nouveau port
   (`U`). Désarmé d'abord, un armement prend un instantané neuf
   [test `arming_again_keeps_the_first_snapshot_and_disarming_first_takes_a_new_one`].
5. **L'annulation** : chacune des trames de la liste ci-dessus, d'un autre client, désarme (`E` à
   0), et le délai passé, rien n'est restauré : les vitesses sont celles que la trame a laissées
   [test `what_changes_the_requested_rates_or_the_mode_cancels_the_lease_restoring_nothing`]. Après
   `:Te#`, `:Td#`, `:ST0#`, cinq recalculs périodiques, `:SXEP` sur la carte 240, et, sur une
   équatoriale, `:T1#` et `:T2#`, le bail court et restaure à son échéance, le suivi laissé tel que
   ces trames l'ont mis
   [test `tracking_on_or_off_the_compensation_and_the_periodic_recomputation_do_not_cancel_it`].
6. **Le statut** : `0,00000,-,0#` au démarrage, sur les deux ports ; `1,60000,U,0#` armé depuis
   l'USB ; les ms restantes décomptent l'horloge de la carte, à la milliseconde ; `0,00000,S,1#`
   après une échéance, qu'un `:SXRL,0#` sans bail ne change pas ; `0,00000,S,0#` après un
   désarmement ; un redémarrage (`:$!#`) et une coupure de courant désarment et oublient le port
   [test `gxrl_answers_four_fixed_width_fields_on_both_ports_and_a_restart_disarms`].
7. **L'instantané, sa forme et ses champs.** 56 chiffres hexadécimaux minuscules puis `#`, sur les
   deux ports ; à l'arrêt, ses champs sont ceux de `:GXDP0#` à `:GXDP3#`, `:GXDB2#` et `:GXDB3#`, les
   négatifs en complément à deux ; `:GXDS` suivi d'un octet répond `#` seul ; deux instantanés
   lisent le temps écoulé entre eux, à la période d'un tour de boucle près (le `micros()` est celui
   du tour de boucle qui lit la trame), et à travers le rebouclage de 2³² µs
   [test `gxds_answers_56_hex_digits_the_axes_and_micros_on_both_ports`].
8. **L'angle moteur de l'instantané** : sur deux axes à 300″ de jeu, inversés pendant le suivi,
   `:GXDS#` lu en boucle sur la raquette pendant 3 s : `pos + backlash_movedSteps`, plus une
   constante par axe, est le décompte des pas du moteur (`Board::steps`) à l'instant de son
   `micros()`, ou à la fin du pas en cours (l'impulsion monte une demi-période après que `pos` ou la
   position dans le jeu a bougé, `Timer.cpp:342-351`), y compris pendant la traversée du jeu, où
   `pos` ne bouge pas ; à l'arrêt, exactement le décompte
   [test `pos_plus_the_backlash_position_in_the_snapshot_is_the_motor_count_through_the_backlash`].
9. **La lecture seule** : `:GXDS#` lu dix fois par seconde sur la raquette pendant 4 s, à travers
   l'inversion des deux axes et la traversée de leur jeu, laisse l'EEPROM, chaque pas des moteurs à
   son instant, `:GXAS#` et `:GXDS#` tels qu'ils sont sur une carte qui ne l'a pas reçu
   [test `gxds_changes_nothing_on_the_board`].

**Ce que la fausse monture ne prouve pas.** Sur l'hôte, `cli()` et `sei()` ne font rien : les
interruptions sont des événements du temps virtuel, qui passent entre deux commandes, jamais
dedans ; toute commande y est atomique. Que le verrou unique tienne sur le Teensy est prouvé par la
suite `test_axes_snapshot` de TeenAstro (non copiée), et se vérifie sur la carte de l'humain
[carte 25].

## 4. Les commandes, une par une

### 4.1 `:GVP#` et `:GVN#` — identifier la monture

- **Réponse** : `TeenAstro#` et `1.6.11#` ou `1.6.12#` (H1), des chaînes fixées à la compilation
  (`Command_G.cpp:250-256` ; `FirmwareDef.h:14-15`).
- **Refus** : aucun.
- **Effets de bord** : aucun. **EEPROM** : aucune écriture.
- **Ce qu'un autre client peut y faire** : rien.

### 4.2 `:Gtf#` et `:Ggf#` — le lieu

- **Réponses.**
  - `:Gtf#` donne la latitude, `[+-]DD*MM:SS#` : signe toujours présent, 2 chiffres de degrés,
    10 caractères (`Command_G.cpp:245-249`).
  - `:Ggf#` donne la longitude, `[+-]DDD*MM:SS#` : 3 chiffres de degrés, 11 caractères
    (`Command_G.cpp:147-153`).
  - Le séparateur des degrés est `*` (0x2A).
  - Le formatage ajoute 0,000139° avant de tronquer, ce qui arrondit à la seconde d'arc
    (`libraries/TeenAstroCommandDef/src/CommandCodec.cpp:251-295`).
- **Convention** : **la longitude est positive à l'ouest**. Le temps sidéral local vaut GAST moins
  longitude/15 (`TelTimer.hpp:336-343`), et la synchronisation GNSS pose l'opposé de la longitude
  du récepteur (`Command_GNSS.cpp:180`).
- **Précision** : la seconde d'arc, choisie par le `f` final (`Command_G.cpp:150, 247`). Elle ne
  dépend pas de la précision globale `:U#`. Sans le `f`, la réponse s'arrête aux minutes.
- **Refus** : aucun. **Effets de bord** : aucun. **EEPROM** : aucune écriture.
- **Ce qu'un autre client peut y faire.**
  - `:St…#` et `:Sg…#` changent le lieu, seulement si la monture est à la maison ou parquée
    (`Command_S.cpp:108-128, 261-294`).
  - `:W0#`, `:W1#`, `:W2#` changent de site **à tout moment**. Ils réinitialisent aussi le modèle
    et resynchronisent la monture sur la maison (`Command_W.cpp:11-25`).
  - `:gs#` fait de même avec le GNSS (`Command_GNSS.cpp:175-195`).
  - Ce changement se voit dans `:GXAS#` : la maison et le modèle changent, et la position saute
    (§ 7). Le lieu lui-même ne se voit qu'en relisant `:Gtf#` et `:Ggf#`.

### 4.3 `:GXrg#` et `:GXrt#` — la réfraction du firmware

- **Réponse** : `y#` si la réfraction est active, `n#` sinon. `:GXrg#` lit `forGoto`, `:GXrt#` lit
  `forTracking` (`Command_GX.cpp:597-606`).
- **Refus** : aucun. **Effets de bord** : aucun. **EEPROM** : lecture de RAM seulement.
- **Ce qu'un autre client peut y faire** : `:SXrg,y#` ou `:SXrt,y#` les changent et écrivent
  l'EEPROM (`Command_SX.cpp:199-228` ; `Refraction.hpp:20-39`). Ce changement est invisible dans
  `:GXAS#`.

### 4.4 `:GXEO#` — le mode de recalage par codeurs

- **Réponse** : `EncodeSyncMode` en décimal suivi de `#` (`Command_GX.cpp:426-429`).
  - 0 : arrêté. 1 à 6 : recalage au-delà de 60′, 30′, 15′, 8′, 4′ ou 2′. 7 : recalage permanent
    (`MountTypes.h:22` ; `MountGotoSync.cpp:169-197`).
- **Refus** : aucun. **Effets de bord** : aucun. **EEPROM** : aucune écriture.
- **Ce qu'un autre client peut y faire** : changer les codeurs, par `:SXE…#` ou `:EM…#`, ce qui
  peut casser H6. Cela se voit dans `:GXAS#`, octet 5 bits 0 et 2, et en relisant `:GXEO#` (§ 7).

### 4.5 `:SrL<ra>#` — poser l'ascension droite de la cible

- **Forme canonique de Cyclops.** `:SrL` suivi de l'AD **en degrés**, v avec 0 ≤ v ≤ 360, écrite en
  décimal avec exactement 9 chiffres après le point, sans signe ni exposant (`%.9f`).
  - Elle fait 18 octets au plus.
  - C'est la forme qu'emploie la raquette sur ce port
    (`libraries/TeenAstroLX200io/src/LX200Client.cpp:665`).
  - Cyclops ramène l'AD dans [0, 360) avant de l'écrire. Un arrondi qui donne `360.000000000` reste
    accepté.
- **Lecture par la carte.** `strtod` sur le reste de la trame, sans test de fin
  (`Command_S.cpp:242-243`). La valeur est acceptée si 0 ≤ f ≤ 360 (`Command_S.cpp:244`).
  - Une valeur vide ou non numérique se lit 0, et elle est **acceptée**.
  - Une virgule après le `L` donne aussi 0.
  - NaN est refusé (la comparaison est fausse).
- **Réponse** : `1` si acceptée, `0` sinon. Un caractère, sans `#` (`Command_S.cpp:258`).
- **Refus** : seulement une valeur hors de [0, 360]. L'état de la monture n'intervient pas : un
  `:SrL` est accepté parqué, en goto ou en guidage.
- **Effets de bord.**
  - L'AD de la cible prend la valeur reçue (`Command_S.cpp:247`). Il n'y a qu'une cible AD/Dec, et
    elle est partagée par tous les clients (`MountTargetCurrent.h:8-9`).
  - Rien d'autre ne change : ni goto, ni suivi, ni la cible en azimut-hauteur, ni le côté de pilier
    demandé.
  - **Sauf à la maison sous l'altitude minimale** (H10) : la sécurité y resynchronise la monture sur
    la maison à chaque contrôle d'altitude, ce qui remet la cible à 0/0 dans les 10 ms qui suivent
    la pose, alors que la réponse a été `1` (`MountQueriesTracking.cpp:327-331, 386-398` ;
    `MountParkHomeController.cpp:281-289`) [test
    `a_target_posed_at_home_below_the_minimum_altitude_is_wiped`]. Seule la relecture le montre.
- **EEPROM** : aucune écriture (`Command_S.cpp:233-260`).
- **Relecture** : `:GXAS#`, octets 52 à 59, qui valent l'AD de la cible divisée par 15, en heures
  (`Command_GX.cpp:179, 188`). Cyclops compare la valeur relue multipliée par 15 avec celle qu'il a
  écrite, à `‹tolérance cible›` près. L'arrondi à 9 décimales en est la seule source notable : au
  plus 5e-10°.
- **Ce qu'un autre client peut y faire** : la remplacer à tout moment, par `:Sr…#` ou `:SrL…#`
  (`Command_S.cpp:233-260`), ou par la cible utilisateur enregistrée (`:CU#`, `:MU#`,
  `Command_C.cpp:60-64` ; `Command_M.cpp:225-231`).
- **Changée d'un octet sur sa lettre `r`** (§ 2.1), la trame devient une autre commande, qui répond
  `1`, la réponse d'une pose réussie, sans poser la cible :
  - `:SM…#`, `:SN…#`, `:SO…#` écrivent `L<valeur>` comme nom d'un des trois sites, à l'EEPROM
    (`Command_S.cpp:173-186`) ; `:Sn…#`, comme nom du site courant (`Command_S.cpp:212-216`) [test
    `one_byte_turns_srl_into_sn_which_writes_the_site_name`] ;
  - `:SU…#` **enregistre la position courante comme position utilisateur**, à l'EEPROM, sans lire
    le reste de la trame (`Command_S.cpp:320-330`) : le prochain `:CU#` ou `:MU#` d'un autre client
    ira là [test `one_byte_turns_srl_into_su_which_stores_the_user_position_and_answers_1`].

  Ni le nom d'un site ni la position utilisateur ne sont dans `:GXAS#` (§ 5.3) : rien sur le fil ne
  le montre (dégradation, R15). La relecture montre la coordonnée non posée : c'est un élément de E
  (§ 6.2, étape 3).

### 4.6 `:SdL<dec>#` — poser la déclinaison de la cible

- **Forme canonique de Cyclops.** `:SdL` suivi de la Dec en degrés, v avec −90 ≤ v ≤ 90, avec un
  signe toujours présent et exactement 9 décimales (`%+.9f`). Elle fait 18 octets au plus. La
  raquette écrit la même chaîne (`libraries/TeenAstroLX200io/src/LX200Client.cpp:668`).
- **Lecture par la carte** : `strtod` sans test de fin, valeur acceptée si −90 ≤ f ≤ 90
  (`Command_S.cpp:91-100`). Les mêmes laxismes que pour `:SrL` s'appliquent.
- **Réponse** : `1` ou `0`, un caractère (`Command_S.cpp:105`).
- **Refus**, **effets de bord**, **EEPROM**, **ce qu'un autre client peut y faire** : comme
  `:SrL`. La Dec de la cible prend la valeur reçue (`Command_S.cpp:98`).
- **Relecture** : `:GXAS#`, octets 60 à 67, en degrés (`Command_GX.cpp:180, 189`).
- **Changée d'un octet** (§ 2.1) : sur sa lettre `d`, comme `:SrL` (§ 4.5), en `:SM`, `:SN`, `:SO`,
  `:Sn` ou `:SU`, et en `:Sr`, qui pose l'AD au lieu de la Dec (un élément de E) ; sur son `S`, en
  `:Td…#`, qui **arrête le suivi** et répond `1` (`Command_T.cpp:77-84`) ; sur son signe, une autre
  Dec, élément de E [test `r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`].

### 4.7 `:CM#` — le sync

- **Forme** : `:CM#`, 4 octets.
- **Garde** : la monture n'est pas parquée, et elle n'est pas « en mouvement » au sens de
  `isSlewing()` (`Command_C.cpp:10-12`). « En mouvement » veut dire :
  - un goto en cours, **attente d'arrivée comprise** (`MountQueriesTracking.cpp:33-38` ;
    `MountMoveTo.cpp:36-48`) ;
  - **ou n'importe quel état de guidage** : impulsion, ST4, boutons, vitesse d'axe `:M1`/`:M2`
    (`MountQueriesTracking.cpp:35-38` ; `MountTypes.h:47`).

  La garde ne teste ni le suivi, ni les moteurs, ni l'erreur de monture, ni la cible.
- **Réponse.**
  - Accepté : `N/A#` (`Command_C.cpp:53-56`).
  - Refusé : **rien**. La réponse reste vide, et le répartiteur n'envoie rien
    (`Command.cpp:115`).
- **Effets de bord, cas normal** (pas de séance `:AA#` ouverte) :
  - **La position devient la cible**, à l'heure de la carte au moment de l'exécution. L'angle
    horaire vaut TSL × 15 − AD de la cible (`Command_C.cpp:49-51`). La cible est convertie en
    angles d'instrument à travers le modèle d'alignement, qui n'est pas modifié
    (`Command_C.cpp:45-52` ; `MountGotoSync.cpp:115-122`). Les angles sont **tronqués** en pas
    (`MountAxes.cpp:82-85`). La position, la consigne et le départ des deux axes sont réécrits
    (`MountAxes.cpp:94-104`).
  - Les compteurs des codeurs sont recalés si les codeurs sont activés
    (`MountGotoSync.cpp:110, 144-156`).
  - L'état « à la maison » est effacé (`MountGotoSync.cpp:111`).
  - **Le suivi démarre** s'il était arrêté (`Command_C.cpp:57` ;
    `MountQueriesTracking.cpp:452-461`). Ce démarrage ouvre aussi une grâce de 10 s pendant
    laquelle la sécurité n'arrête pas le suivi (`MountQueriesTracking.cpp:458` ;
    `Application.cpp:206-213, 216-229`). Ce que cela change, détaillé ci-dessous.
  - **Le côté de pilier demandé est consommé.** Si un client a envoyé `:SmE#` ou `:SmW#` sans
    l'utiliser, le sync se fait de ce côté, puis la demande est effacée (`Command_C.cpp:14-19` ;
    `Command_S.cpp:189-211`).
  - La cible n'est pas modifiée : le sync la lit seulement.
- **Sur une monture au suivi arrêté**, le cas du recalage d'OPM au démarrage (§ 6.8) ; la
  dégradation l'excluait par sa précondition P6, retirée depuis (§ 0). Le sync y change :
  - **le suivi**, qui démarre, au sidéral, avec les décalages de vitesse en place
    (`MountQueriesTracking.cpp:452-461`) ;
  - **la sécurité** : la grâce de 10 s s'ouvre, **seulement parce que le suivi était arrêté**. Si le
    suivi tourne déjà, il n'y a pas de grâce [test
    `f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking`]. Pendant la grâce, une
    position sous l'altitude minimale n'arrête rien, et l'erreur vient après [test
    `f8_from_a_stopped_tracking_the_altitude_check_waits_10_s`] ; une limite d'axe lève son erreur
    tout de suite, et seul l'arrêt du suivi attend la fin de la grâce
    (`MountQueriesTracking.cpp:276-293, 386-398`) [test
    `s36_an_axis_limit_raises_its_error_even_during_the_grace`] ;
  - **« à la maison »**, effacé par le sync lui-même (`MountGotoSync.cpp:111`) comme par le
    démarrage du suivi (`MountQueriesTracking.cpp:459`). Hors de la maison, la carte refuse `:St` et
    `:Sg` (`Command_S.cpp:113, 266`) ;
  - **la lecture du GNSS**, qui cesse avec « à la maison » (`Command_GNSS.cpp:33`) : ses drapeaux
    tombent 2 s plus tard (H7). La mise à l'heure GNSS de la carte, si elle n'avait pas encore eu
    lieu, n'aura plus lieu avant un retour à la maison (`Command_GNSS.cpp:40-55`).

  Le modèle, lui, ne change pas. [test `cm_on_a_stopped_mount_starts_tracking_and_leaves_home`]. Dans
  OPM, la montée du § 6.5, un `:MA#`, a déjà effacé « à la maison » avant le sync
  (`MountGotoSync.cpp:418`), sans démarrer le suivi (§ 4.12).
- **Effets de bord dans une séance `:AA#` ouverte** (H8) : le sync devient une étoile
  d'alignement (`Command_C.cpp:26-44`). Au premier, la monture est synchronisée et une référence
  est ajoutée au modèle. Au second, le modèle est recalculé (`closeTwoStarAlignment`,
  `Command_A.cpp:7-27`), déclaré valide, et la séance est close.
- **Dans une séance par étoiles ouverte** (§ 4.13), le sync reste un sync : il n'ajoute pas
  d'étoile. Mais les étoiles déjà prises sont enregistrées dans le repère des axes posé par la
  première, et le sync déplace l'origine de ce repère sans les réécrire (`Command_A.cpp:259-264,
  285-289`) : il fausse la séance.
- **EEPROM** : aucune écriture sur le chemin. `Command_C.cpp` ne touche l'EEPROM que pour `:CU#`, en
  lecture (`Command_C.cpp:63-64`). Aucune écriture non plus dans `syncEqu`, `syncInstr`,
  `syncAxis`, `syncEwithT` (`MountGotoSync.cpp:105-156` ; `MountAxes.cpp:94-104`), ni dans
  `startSideralTracking` et `computeTrackingRate` (`MountQueriesTracking.cpp:170-193, 452-461`).
  `closeTwoStarAlignment` n'écrit pas l'EEPROM directement ; la bibliothèque du modèle qu'elle
  appelle n'a pas été relue en entier [I].
- **Relecture** : `:GXAS#`, octets 12 à 27 (position) contre la position posée, à
  `‹tolérance sync›` près. Cette tolérance couvre :
  - la troncature en pas, moins d'un pas par axe ;
  - le suivi entre le sync et la lecture, quantifié au pas ;
  - le décalage de vitesse en cours multiplié par le temps écoulé, s'il n'est pas nul ;
  - l'aller-retour à travers le modèle [I : négligeable devant un pas].

  Cyclops vérifie aussi que l'octet 0 bit 7 (côté de pilier), l'octet 1 bit 3 (modèle valide) et
  l'octet 99 (références d'alignement) n'ont pas changé (§ 6.2).
- **Ce qu'un autre client peut y faire** :
  - changer la cible entre la pose de Cyclops et son `:CM#` ;
  - laisser une séance `:AA#` ouverte, ou une demande de côté `:Sm…#` ;
  - faire un goto, un guidage ou parquer : le sync de Cyclops est alors refusé ;
  - synchroniser lui-même, ou changer de site (§ 4.2) : la position de Cyclops est écrasée.
- **Changée d'un octet** (§ 2.1) [test
  `r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`] :
  - en `:CU#` : **la cible devient la position utilisateur** lue de l'EEPROM, ses heures lues comme
    des degrés (§ 9, constat 26), et la monture est synchronisée dessus ; la réponse est `N/A#`,
    celle de `:CM#` (`Command_C.cpp:60-70`) [test
    `one_byte_turns_cm_into_cu_which_poses_the_target_and_syncs`]. La cible d'avant, P, est perdue ;
  - en `:CA#` : un sync sur la cible en hauteur-azimut, la cible en AD/Dec laissée ; réponse
    `N/A#` (`Command_C.cpp:71-77`) ;
  - en `:CS#` : le même sync que `:CM#`, sans réponse (`Command_C.cpp:22-57`) ;
  - en `:RM#` : la vitesse de rappel des déplacements à la main changée, sans réponse
    (`Command_R.cpp:9-38`), relue à l'octet 1 bits 0-2.

### 4.8 `:MS#` — le goto vers la cible

- **Forme** : `:MS#`, 4 octets.
- **Calcul.** L'angle horaire de la cible est calculé au TSL de la carte au moment de l'exécution
  (`Command_M.cpp:214-215`). Il est converti en hauteur et azimut avec la réfraction `forGoto`
  (`MountGotoSync.cpp:356`).
- **Réponse** : **un seul caractère**, `'0'` + code, sans `#` (`Command_M.cpp:221-222`). Les
  contrôles se font dans cet ordre (`MountGotoSync.cpp:364-421`) :

  | Caractère | Code | Cause | Source |
  |---|---|---|---|
  | `0` | 0 | accepté, goto lancé | `MountGotoSync.cpp:418-420` |
  | `1` | 1 | hauteur sous `minAlt` − 1e-4° | `MountGotoSync.cpp:373-374` |
  | `8` | 8 | hauteur au-dessus de `maxAlt` + 1e-4° | `MountGotoSync.cpp:375-376` |
  | `6` | 6 | hors des limites d'axe | `MountGotoSync.cpp:378-379` |
  | `;` | 11 | moteurs désactivés | `MountGotoSync.cpp:399-400` |
  | `5` | 5 | un goto est déjà en cours | `MountGotoSync.cpp:401-405` |
  | `7` | 7 | un axe de guidage est occupé | `MountGotoSync.cpp:406-407` ; `Axis.hpp:319-322` |
  | `4` | 4 | parqué | `MountGotoSync.cpp:408-409` |
  | `<` `>` `?` | 12, 14, 15 | erreur de monture : hauteur, axe 1, axe 2 (code = erreur + 10) | `MountGotoSync.cpp:415-416` ; `MountTypes.h:30-39` |

  Codes que `:MS#` ne rend jamais, et pourquoi :
  - `@` (16) et `A` (17) : les erreurs « sous le pôle » et « méridien » sont effacées avant le
    contrôle (`MountGotoSync.cpp:413-414`), elles ne refusent donc pas un goto ;
  - `;` venu de l'erreur « défaut moteur » (1 + 10) : cette erreur n'est levée que si le drapeau de
    défaut d'un axe est vrai (`MountQueriesTracking.cpp:368-370`), et ce drapeau n'est jamais écrit
    après son initialisation à faux (`Axis.hpp:12` ; aucune autre affectation dans le firmware) ;
  - `=` (13) : l'erreur « capteur de limite » n'est jamais levée (aucun `setError` ne la pose) ;
  - 2, 3 et 9 : aucun chemin de `:MS#` ne les rend.

  Cyclops décode quand même tous les caractères de la table : un code inattendu est une réponse
  invalide (D4).
- **Tout refus remet l'état de goto à « aucun »** (`MountGotoSync.cpp:357-360, 374, 376, 379,
  382-385`), même si un goto était en cours. Les conséquences :
  - un goto en cours n'est plus piloté : `moveTo()` n'est appelé que si un goto est déclaré
    (`MountQueriesTracking.cpp:358-359`). Sans goto déclaré, l'interruption sidérale ramène les
    intervalles de pas à la vitesse de suivi (`Timer.cpp:269-313`). [I] L'axe continue donc vers
    son ancienne consigne à la vitesse de suivi [carte 9] ;
  - le code `5` pose en plus une demande d'arrêt (`MountGotoSync.cpp:403`) que plus rien ne traite,
    et que le goto suivant ne remet pas à zéro (`MountGotoSync.cpp:82-99`). Elle freine ce goto dès
    son premier tour (`MountMoveTo.cpp:98-122`) : le goto suivant s'arrête aussitôt, loin de sa
    cible [test `a_goto_after_a_goto_refused_with_5_stops_at_once`]. Cela vaut pour tout goto qui
    passe par `goTo`, `:MA#` compris (§ 4.12).

  C'est pourquoi **Cyclops n'émet jamais `:MS#` tant que l'état relu montre un goto**, attente
  d'arrivée comprise.
- **Effets de bord d'un goto accepté.**
  - L'état de goto passe à « équatorial », code 1 (`MountGotoSync.cpp:357-358`).
  - Les consignes d'axe sont posées, et une attente d'arrivée précédente est annulée
    (`MountGotoSync.cpp:82-99`).
  - Le courant des moteurs passe au courant de goto. C'est un réglage du driver par SPI, pas une
    écriture EEPROM (`MountMoveTo.cpp:186-193`).
  - L'état « à la maison » est effacé (`MountGotoSync.cpp:418`).
  - Le suivi démarre s'il était arrêté (`Command_M.cpp:217-220`).
  - **Les décalages de vitesse ne sont pas touchés.** Ils s'appliquent pendant le goto, où la
    compensation est calculée sur la cible (`MountQueriesTracking.cpp:149-155`), et après.
  - La cible n'est pas modifiée.
  - **La cible partagée n'est lue qu'au lancement** (`Command_M.cpp:210-224`) : pendant le goto, la
    compensation part des cibles d'axe (`MountQueriesTracking.cpp:149-155` ; `MountAxes.cpp:116-122`).
    Une cible posée pendant le goto change ce que `:GXAS#` lit aux octets 52 à 67, pas où va le goto
    [test `the_goto_does_not_read_the_shared_target_after_its_start`]. C'est ce qui fonde le goto
    vers une cible recadrée, « poser C, `:MS#`, restaurer T0 » (§ 6.3).
  - **Une spirale à son premier tour ne le refuse pas.** Au premier appel qui suit `:M@…#`, la
    spirale ne fait que noter son point de départ, et n'a pas encore d'état de guidage
    (`MountQueriesTracking.cpp:498-507`) ; elle ne bouge un axe qu'après 200 ms
    (`MountQueriesTracking.cpp:522`), jamais pendant un goto (`MountMove.cpp:88-91`), et elle reste
    armée jusqu'à 300 s (`MountQueriesTracking.cpp:514-519`). Un `:MS#` dans ces 200 ms est accepté
    (`0`) ; à l'arrivée, la spirale reprend, et le tube quitte la cible qu'on vient de centrer ; passé
    les 200 ms, `:MS#` est refusé `7` [test
    `ms_in_the_first_200_ms_of_a_spiral_is_accepted_and_the_spiral_resumes_after`]. D'où « aucune
    spirale » aux préconditions du goto de centrage (§ 6.3, étape 1).
- **Déroulement.** Pendant le goto, la consigne mécanique avance avec le suivi
  (`MountQueriesTracking.cpp:346-357`). L'arrivée est jugée quand l'écart de chaque axe à sa
  consigne est au plus d'un pas, ou du pas de suivi par tick s'il est plus grand (`Axis.hpp:72-79`).
  Suit
  l'attente de `slewSettleDuration` secondes, puis l'état de goto revient à « aucun »
  (`MountMoveTo.cpp:36-48, 160-170`).
- **EEPROM** : aucune écriture sur le chemin (`MountGotoSync.cpp:354-421` ;
  `MountQueriesTracking.cpp:452-461`). Le seul `XEEPROM.write` de `MountMoveTo.cpp` concerne
  l'abandon d'un parcage (`MountMoveTo.cpp:104-110`).
- **Relecture** : `:GXAS#`.
  - Pendant tout le goto, attente comprise : octet 0 bit 1 = 1, et octet 100 bits 5-7 = 1.
  - À l'arrivée : ces deux champs reviennent à 0, et la position vaut la cible à
    `‹tolérance centrage›` près.
  - Un goto court avec une attente nulle peut être fini avant la première relecture. Le goto se
    juge alors sur la position, pas sur l'état.
- **Ce qu'un autre client peut y faire.**
  - `:Q#` arrête le goto (`Command_Q.cpp:9-14`).
  - Un autre goto provoque l'effet décrit plus haut.
  - Une erreur de limite ou de hauteur l'abandonne (`MountQueriesTracking.cpp:276-290, 386-396`).
  - Un changement de site resynchronise la monture sur la maison (§ 4.2).
- **Changée d'un octet** (§ 2.1) [test
  `r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`] :
  - en `:Me#`, `:Mw#`, `:Mn#` ou `:Ms#` : **un axe lancé en « boutons », sans réponse et sans fin**
    (`Command_M.cpp:158-180` ; F11 de la dégradation) : le guidage relu vaut 3, et l'axe court
    encore une minute plus tard [test `one_byte_turns_ms_into_mn_a_move_without_end`] ;
  - en `:MU#` : un goto vers la position utilisateur, qui remplace la cible (`Command_M.cpp:225-240`) ;
    en `:MA#` : un goto vers la cible en hauteur-azimut (§ 4.12) ;
  - en `:CS#` : un sync sur la cible, sans réponse, au lieu d'un goto vers elle (§ 4.7) ;
  - en `:TS#` : le suivi solaire, sans réponse (`Command_T.cpp:26-31`), qui change le mode et
    l'octet 68 ;
  - en `:M@#` : une spirale armée, de champ nul, qui ne bouge pas ; elle répond `1`, que la table
    ci-dessus lit « sous la hauteur minimale » (`Command_M.cpp:288-300`).

### 4.9 `:SXRr,<hex16>#` — le décalage de vitesse en ascension droite

- **Forme canonique de Cyclops.** `:SXRr,` suivi de 16 chiffres hexadécimaux minuscules. Ce sont
  les 8 octets du `double` IEEE 754 ρ, en petit-boutiste, octet 0 en tête. La trame fait 23 octets.
  La liaison la construit seule, d'après la valeur que la boucle lui demande ; aucun client ne
  construit une trame (§ 0).
  *Remplace « que le pointage lui demande ; le pointage ne construit jamais une trame » [décision 1
  de l'architecte, 2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7].*
  - ρ est fini, et |ρ| ≤ `‹borne›`.
  - **`‹borne›` vaut 1 pour ρ, et 15″ par seconde sidérale pour δ (§ 4.10)** [arbitrage de
    l'architecte, 2026-10-17, E11-4]. *Pourquoi* : c'est aussi **la borne du tort** qu'un décalage
    de vitesse orphelin peut faire, celui que personne n'annule (une boucle figée, une liaison tuée,
    un Pi qui redémarre : § 6.4 ; dégradation, S83 à S86) (*Remplace « un pointage figé »*). Avec
    |ρ| ≤ 1, la vitesse en angle horaire, 1 − ρ, reste entre 0 et 2 fois le sidéral : au pire la
    monture se comporte comme suivi arrêté ou suivi double, jamais comme une monture lancée. δ ≤
    15″/s est du même ordre, la vitesse sidérale à l'équateur céleste. La tenue n'en demande pas
    plus : elle corrige la dérive d'une carte qui suit déjà le ciel.
  - Le banc à scène accélérée (une scène qui défile à k fois le sidéral, ρ = 1 − k) demande une
    borne plus large : c'est **un paramètre du banc**, jamais la valeur du produit.
  - **Si ρ = 0**, les 16 chiffres sont des `0`.
  - **Si ρ ≠ 0, l'octet 0 vaut 0xff**, c'est-à-dire que les 8 bits de poids faible de la mantisse
    sont forcés à 1. L'écart relatif que cela crée est au plus 255 × 2^-52, environ 6e-14.
  - *Pourquoi* : une trame altérée, où il manque un chiffre ou qui est tronquée (§ 2.6), passe par
    la lecture de repli, qui lit le préfixe décimal du texte (ci-dessous). Avec un texte qui
    commence par `f` ou par `0`, le préfixe décimal vaut 0, et le décalage de vitesse retombe à
    zéro au lieu de prendre une valeur quelconque. Sans cette règle, un texte qui commence par un
    chiffre de 1 à 9 se lit comme ce chiffre, soit un décalage de plusieurs fois la vitesse
    sidérale.
- **Unité et sens.**
  - ρ est le décalage de vitesse en AD par rapport au suivi sidéral, en secondes d'AD par seconde
    sidérale : la convention ASCOM de `RightAscensionRate` (`Command_SX.cpp:280-281`).
  - La carte pose la vitesse en angle horaire à 1 − ρ (`Command_SX.cpp:291`), dans l'unité où
    1 vaut 360° par jour sidéral (`Axis.hpp:276` ; `MountAxes.cpp:23-31`).
  - ρ > 0 ralentit l'angle horaire : le pointage dérive vers les AD croissantes
    (`MountQueriesTracking.cpp:146, 163-164`)
    [test `the_offset_moves_the_pointing_with_the_sign_and_the_scale_of_the_contract`].
  - Le pilote ASCOM du dépôt envoie la valeur ASCOM telle quelle
    (`TeenAstroASCOM_V7/TeenAstroASCOM_V7/TelescopeDriver/RARateConversion.cs:12-17`).
- **Lecture par la carte.**
  - Exactement 16 chiffres hexadécimaux, majuscules ou minuscules, suivis de la fin de la trame :
    lus comme les octets du `double` (`Command_SX.cpp:12-42`).
  - Sinon, `strtod` sur le texte, sans aucun cas d'erreur (`Command_SX.cpp:285-289`).
  - La virgule n'est pas vérifiée : la valeur est lue à partir de `command[5]`
    (`Command_SX.cpp:283`).
- **Réponse** : `1`, toujours (`Command_SX.cpp:293`).
- **Refus** : aucun. **Aucune borne, aucun test de finitude** : NaN, l'infini et une valeur énorme
  sont acceptés avec `1` (`Command_SX.cpp:279-295`). Seule la vitesse résultante de chaque axe est
  écrêtée à ±16 fois le sidéral (`MountQueriesTracking.cpp:166-167`), en silence
  [test `near_the_zenith_an_axis_rate_is_clipped_at_16_in_silence`]. [I] Ce que devient un NaN
  dans cet écrêtage n'est pas établi. C'est à l'encodeur de Cyclops de borner, et de refuser tout
  ce qui n'est pas fini.
- **Effets de bord.**
  - Le mode de suivi passe à « cible », code 3 (`Command_SX.cpp:290`). Puis il repasse à
    « sidéral », code 0, si la vitesse en angle horaire vaut exactement 1 et le décalage de vitesse
    en Dec exactement 0 (`MountQueriesTracking.cpp:172-173`).
  - En alt-az, les vitesses des deux axes sont recalculées sur-le-champ
    [test `sxr_changes_the_axis_rates_in_the_loop_turn_that_reads_it`]. Le calcul fait une
    différence finie sur ±60 secondes sidérales autour de la position, ou autour de la cible pendant
    un goto (`MountQueriesTracking.cpp:136-168, 191-192`)
    [test `the_offset_crosses_a_goto_and_applies_during_it_on_the_target`]. Il est refait chaque
    seconde sidérale (`MountQueriesTracking.cpp:363-364` ; `Application.cpp:39, 221`)
    [test `the_axis_rates_are_recomputed_once_a_sidereal_second_and_constant_between`].
  - **Entre deux recalculs, la vitesse de chaque axe est constante**, et son pas de suivi avec elle :
    après l'initialisation de la carte (`EEPROM.cpp:239-244`), seul `computeTrackingRate(true)` les
    écrit (`MountQueriesTracking.cpp:170-193` ; `MountAxes.cpp:23-31`), appelé par ce recalcul,
    par une trame qui pose une vitesse de suivi (ci-dessous, « Ce qu'un autre client peut y
    faire »), au démarrage du suivi et à la fin d'un déplacement à vitesse d'axe (`MountQueriesTracking.cpp:110-115, 364, 457, 471`)
    [test `the_axis_rates_are_recomputed_once_a_sidereal_second_and_constant_between`].
  - **Pendant un déplacement à la main**, `:Me#`, `:Mw#`, `:Mn#` ou `:Ms#` (le guidage « boutons »,
    `GuidingRecenter` : `Command_M.cpp:161-179` ; `MountMove.cpp:65-69`), **le suivi continue sur
    l'axe déplacé, et le décalage de vitesse s'y applique toujours** : seule la vitesse d'axe ASCOM,
    `GuidingAtRate`, suspend les pas de suivi d'un axe (`MountQueriesTracking.cpp:349-355`)
    [test `a_hand_move_keeps_tracking_and_the_offset_on_the_moved_axis`].
  - **Suivi arrêté, le décalage de vitesse n'a pas d'effet**, car les vitesses d'axe valent 0
    (`MountQueriesTracking.cpp:140-145`). Il est gardé, et s'applique dès que le suivi redémarre
    (`startSideralTracking`, `MountQueriesTracking.cpp:452-461`, n'y touche pas)
    [test `with_tracking_stopped_the_offset_does_nothing_is_kept_and_applies_at_restart`].
  - **La valeur est absolue, pas additive.** Elle remplace toute la vitesse en angle horaire. Une
    vitesse de base solaire (0,99727) ou lunaire (0,96237), posée par un autre client
    (`MountTypes.h:58-60` ; `Command_T.cpp:26-37`), est perdue, et son mode est remplacé par
    « cible ». [I] Pour garder une base b, il faudrait envoyer ρ = 1 − b + la correction. Cyclops
    ne compose pas de base : une vitesse de suivi changée pendant une tenue la suspend, et la tenue
    ne reprend que sur une action de l'utilisateur ou une nouvelle cible [arbitrage de
    l'architecte, 2026-10-17, E11-6, option A] (dégradation, S75). La cible qui bouge sur le ciel
    ne rouvre pas ce point [H, 2026-10-17] : la Lune relève du suivi brut de TeenAstro, sa vitesse
    lunaire posée à la raquette suspend la tenue ; une planète est tenue comme une position fixe,
    celle du goto (dégradation, § 5.11, « Ce qui a été arbitré »).
  - **Persistance** : le décalage de vitesse reste tant que rien ne le remplace. Il traverse les
    gotos (`MountGotoSync.cpp:82-99` n'y touche pas)
    [test `the_offset_crosses_a_goto_and_applies_during_it_on_the_target`]. Il est perdu au
    redémarrage de la carte.
- **EEPROM** : aucune écriture (`Command_SX.cpp:279-295` ; `MountQueriesTracking.cpp:136-193`).
- **Relecture.**
  - `:GXAS#`, octets 68 à 75, valent 1 − (vitesse en angle horaire) (`Command_GX.cpp:181, 190`),
    soit fl(1 − fl(1 − ρ)) en arithmétique `double`.
  - [I] Pour |ρ| ≤ 1/2, l'écart à ρ est au plus 2^-53. Pour |ρ| < 2^-54, la valeur relue est 0.
  - [I] Sous `‹borne›`, |ρ| ≤ 1, l'écart reste au plus 2^-53 : pour ρ dans [1/2, 1], 1 − ρ est
    exact (lemme de Sterbenz) et 1 − (1 − ρ) aussi, puisque ρ y est représentable ; pour ρ dans
    [−1, −1/2], 1 − ρ, dans [3/2, 2], s'arrondit d'au plus 2^-53, et 1 − (1 − ρ) est exact (Sterbenz).
    La liaison juge donc la relecture en recalculant fl(1 − fl(1 − ρ)) elle-même, en `double`, au
    bit près, comme δ (§ 4.10).
  - Le mode de suivi est dans l'octet 0, bits 2 et 3.
- **Ce qu'un autre client peut y faire.**
  - L'effacer : `:TQ#`, `:TS#`, `:TL#`, `:TT#`, `:TR#`, `:T+#`, `:T-#` (`Command_T.cpp:14-58` ;
    `MountQueriesTracking.cpp:261-267`).
  - Le remplacer : `:ST…#` (`Command_S.cpp:295-319`), `:SXRh,…#` (`Command_SX.cpp:296-302`), un
    autre `:SXRr`.
  - Tout réglage moteur qui recalcule les rapports remet le suivi au sidéral
    (`MountQueriesTracking.cpp:412-449`).
  - Arrêter le suivi (`:Td#`, `:ST0#`, une erreur de limite) rend le décalage de vitesse inopérant
    sans l'effacer.
  - Ce que la tenue fait de chacun de ces gestes est à la dégradation (S73, S75, S76).

### 4.10 `:SXRd,<hex16>#` — le décalage de vitesse en déclinaison

- **Forme canonique** : comme `:SXRr` (§ 4.9), avec δ à la place de ρ, y compris la règle de
  l'octet 0, et |δ| ≤ `‹borne›`, 15″ par seconde sidérale (§ 4.9).
- **La signature** [arbitrage de l'architecte, 2026-10-17, E11-3]. Pendant une tenue, Cyclops ne
  pose jamais δ = 0 exactement, mais **la plus petite valeur canonique non nulle** : le `double`
  dont les 8 octets valent `ff 00 00 00 00 00 00 00` (octet 0 en tête), soit `:SXRd,ff00000000000000#`,
  255 × 2^-1074, environ 1,3e-321″ par seconde sidérale, un mouvement nul à toute échelle. Ainsi
  **tout δ que Cyclops pose pendant une tenue a son octet 0 à 0xff**, et la relecture au bit près
  (ci-dessous) le montre. La liaison s'en sert à l'ouverture qui suit un redémarrage du Pi, quand la
  marque « en vol » (§ 6.4) est perdue avec `/run`. [I] Cette valeur est un nombre dénormalisé : la
  carte la copie telle quelle à la pose et à la relecture (`Command_SX.cpp:12-42, 315` ;
  `Command_GX.cpp:70-73, 182, 191`), sans calcul ; ce que son calcul de dérive en fait (zéro, ou presque)
  est sans effet.
  - L'annulation (§ 6.4, étape 3) pose δ = 0 exactement, tout à zéro : elle n'est pas « pendant
    une tenue », et un décalage annulé n'a rien à signer.
- **Unité et sens.**
  - δ est en secondes d'arc **par seconde sidérale**. La dérive est calculée sur une fenêtre de
    60 unités de temps (`MountQueriesTracking.cpp:138, 147`), et les vitesses qui en sortent sont
    en multiples du sidéral (`MountQueriesTracking.cpp:132-133`)
    [test `the_offset_moves_the_pointing_with_the_sign_and_the_scale_of_the_contract`].
  - Le commentaire du firmware dit « arcsec/s » (`Command_SX.cpp:304`), et la convention ASCOM est
    la seconde de temps. L'écart entre les deux, 0,27 %, est sans effet pour une boucle fermée.
  - δ > 0 fait croître la Dec (`MountQueriesTracking.cpp:147, 163-164`)
    [test `the_offset_moves_the_pointing_with_the_sign_and_the_scale_of_the_contract`].
- **Lecture** : comme `:SXRr` (`Command_SX.cpp:307-313`).
- **Réponse** : `1` si la compensation est sur deux axes, sinon `0`, sans rien changer
  (`Command_SX.cpp:305-322`). En alt-az, c'est toujours `1` ; hors alt-az, `0` sans la
  compensation sur deux axes (H3)
  [test `sxr_changes_the_axis_rates_in_the_loop_turn_that_reads_it`].
- **Effets de bord** : le mode passe à « cible », et le décalage de vitesse en Dec prend δ tel quel
  (`Command_SX.cpp:314-316`). Le reste est comme pour `:SXRr` : recalcul immédiat
  [test `sxr_changes_the_axis_rates_in_the_loop_turn_that_reads_it`], sans effet si
  le suivi est arrêté, retour au mode sidéral si les deux décalages de vitesse sont nuls.
- **EEPROM** : aucune écriture (`Command_SX.cpp:303-323`).
- **Relecture** : `:GXAS#`, octets 76 à 83, **au bit près** (`Command_GX.cpp:182, 191`).
- **Ce qu'un autre client peut y faire.**
  - Le remettre à 0 : `:TQ#`, `:TS#`, `:TL#`, `:TR#`, `:T+#`, `:T-#`.
  - Le remplacer : `:TT#` (le décalage de vitesse enregistré, `Command_T.cpp:53-58`), un autre
    `:SXRd`.
  - `:ST…#` ne touche pas la Dec.

### 4.11 `:Sz<az>#` et `:Sa<alt>#` — poser la cible en hauteur-azimut

- **Forme canonique de Cyclops.**
  - `:Sz` suivi de l'azimut a, 0 ≤ a < 360, écrit `DDD*MM:00` : trois chiffres de degrés, `*`, deux
    chiffres de minutes, puis `:00`.
  - `:Sa` suivi de la hauteur h, −90 ≤ h ≤ 90, écrite `sDD*MM:00` : un signe toujours présent, deux
    chiffres de degrés, `*`, deux chiffres de minutes, puis `:00`.
  - La valeur est arrondie à la minute d'arc, la retenue portée sur les degrés : jamais `60` minutes,
    un azimut qui s'arrondit à 360° s'écrit `000*00:00`. Chaque trame fait 13 octets.
- **Pourquoi cette forme ne dépend pas de la précision globale `:U#`** (§ 8 excluait `:Sz` et `:Sa`
  pour ce motif). La lecture passe par `dmsToDouble`
  (`libraries/TeenAstroCommandDef/src/CommandCodec.cpp:132-213`) :
  - en haute précision, la valeur du démarrage (`Command.cpp:31`), elle doit faire exactement 9
    caractères, et les secondes sont lues (`CommandCodec.cpp:145-149, 190-199`) ;
  - en basse précision, elle peut faire 6 ou 9 caractères. Sur 9 caractères, la forme est acceptée,
    mais **les secondes ne sont pas lues** et valent 0 (`CommandCodec.cpp:150-163, 190`).

  Avec des secondes nulles, les deux précisions lisent donc la même valeur, degrés + minutes/60
  [test `sz_sa_canonical_form_reads_the_same_in_both_precisions`]. La minute d'arc suffit à ce que
  Cyclops en fait : un mouvement, qui ne pose aucune vérité durable (§ 4.12). L'autre voie, un goto
  équatorial calculé par Cyclops (`:SrL`, `:SdL`, `:MS#`), n'est pas retenue pour la montée : elle
  remplacerait la cible en AD/Dec qu'un autre client a posée, elle dépendrait du temps sidéral de la
  carte au moment de l'exécution, et `:MS#` démarre le suivi (§ 4.8).
- **Lecture par la carte.** Le séparateur des degrés est `:`, `*` ou l'octet 223, celui des secondes
  `:` ou `'`. Les degrés sont bornés à [0, 360] pour `:Sz`, à [−90, 90] pour `:Sa`, les minutes et les
  secondes à [0, 59] (`CommandCodec.cpp:165-213`).
- **Réponse** : `1` si la valeur est acceptée, `0` sinon. Un caractère, sans `#`
  (`Command_S.cpp:35-36, 338-339` ; `Command.cpp:150-152`).
- **Refus** : une valeur hors de la forme ou des bornes. Les valeurs canoniques sont toujours dans les
  bornes : un `0` vient d'une trame ou d'une réponse altérée, et c'est une réponse invalide (D4).
- **Effets de bord.**
  - La hauteur ou l'azimut de la **cible en hauteur-azimut** prend la valeur reçue. Cette cible est
    distincte de la cible en AD/Dec, et partagée par tous les clients (`MountTargetCurrent.h:6-9`).
    Elle n'est lue que par `:MA#`, `:CA#` et le push-to (`Command_M.cpp:72` ; `Command_C.cpp:74` ;
    `Command_E.cpp:71, 100, 122`).
  - **La cible en AD/Dec n'est pas touchée** : la montée ne fait pas perdre celle d'un autre client.
  - Rien d'autre ne change. La synchronisation sur la maison remet cette cible à 0/0
    (`MountParkHomeController.cpp:288-289`) : au démarrage de la carte, à l'ouverture d'une séance
    (§ 4.13), et à la maison sous l'altitude minimale (H10).
- **EEPROM** : aucune écriture (`Command_S.cpp:31-38, 334-341`).
- **Relecture** : **aucune**. Cette cible n'est ni dans `:GXAS#`, ni dans aucune lecture du jeu fermé.
  Une trame altérée mais acceptée ne se voit qu'à l'arrivée du goto qui la vise, par la position
  relue (§ 4.12). C'est la raison pour laquelle cette cible ne sert qu'à des mouvements : l'arrivée se
  juge sur la position relue, et la résolution qui suit dit où pointe vraiment le tube.
- **Ce qu'un autre client peut y faire** : la remplacer à tout moment, par `:Sz` ou `:Sa` dans
  n'importe quelle précision. Le `:MA#` de Cyclops va alors ailleurs, et seule l'arrivée le montre.

### 4.12 `:MA#` — le goto en hauteur-azimut

- **Forme** : `:MA#`, 4 octets.
- **Le repère : celui du modèle courant.** La cible en hauteur-azimut (§ 4.11) est convertie en
  angles d'instrument **à travers le modèle d'alignement courant**, sa matrice et ses termes de tête
  (`Command_M.cpp:72-73` ; `MountGotoSync.cpp:317-349, 364-392`). `:MA#` vise donc la hauteur et
  l'azimut **du modèle**, le repère même de la hauteur et de l'azimut que rapporte `:GXAS#` (octets 28
  à 43 ; `MountGotoSync.cpp:274-277`), et pas des angles bruts d'axes.
  - Sans modèle valide, c'est le modèle synthétique, une rotation pure autour de la verticale
    (`EEPROM.cpp:329-341`) : les deux repères coïncident, à cette rotation près.
  - Avec un modèle valide, les axes atteints diffèrent de la hauteur et de l'azimut visés de la
    correction du modèle [test `ma_aims_in_the_frame_of_the_current_model`].
  - Dans une séance ouverte, le modèle courant est celui de la séance, qui change à chaque étoile
    à partir de la deuxième (§ 4.14).
  - Aucun temps sidéral n'intervient, et aucune réfraction n'est appliquée à la cible : le goto vise
    le même point quelle que soit l'heure de son exécution.
- **Réponse** : **un seul caractère**, `'0'` + code (`Command_M.cpp:74-75`). Les contrôles, leur
  ordre et les codes sont ceux de `:MS#`, qui passe par le même `goToHor` (§ 4.8, table ;
  `MountGotoSync.cpp:364-421`). Le code `2` qu'annonce le commentaire du firmware
  (`Command_M.cpp:64-69`) n'est jamais rendu. `1` vient aussi d'une cible remise à 0/0 à la maison
  sous l'altitude minimale (H10) [test `h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused`].
- **Tout refus remet l'état de goto à « aucun »**, et le code `5` abandonne le goto en cours et laisse
  la demande d'arrêt qui freine le suivant, comme pour `:MS#` (§ 4.8). D'où la même règle : **jamais
  `:MA#` tant que l'état relu montre un goto**, attente d'arrivée comprise.
- **Effets de bord d'un goto accepté.**
  - L'état de goto passe à « azimut-hauteur », code 2 (`MountGotoSync.cpp:386-391`).
  - Les consignes d'axe sont posées, et « à la maison » est effacé (`MountGotoSync.cpp:82-99, 418`).
  - **Le suivi ne démarre pas** : `:MA#` n'appelle pas `startSideralTracking`
    (`Command_M.cpp:63-77`), à la différence de `:MS#` (`Command_M.cpp:217-220`). Suivi arrêté, le
    tube s'arrête au point visé et y reste [test `ma_aims_in_the_frame_of_the_current_model`].
  - **Suivi actif, les consignes avancent avec le suivi pendant le goto**
    (`MountQueriesTracking.cpp:346-357`) : l'arrivée est décalée du point visé du mouvement du ciel
    pendant le goto.
  - Les décalages de vitesse, la cible en AD/Dec et la cible en hauteur-azimut ne sont pas touchés.
- **Déroulement** : celui de `:MS#` (§ 4.8), attente d'arrivée comprise.
- **EEPROM** : aucune écriture (le chemin de `goToHor` et `goTo`, § 4.8).
- **Relecture** : `:GXAS#`. Pendant le goto, octet 0 bit 1 = 1 et octet 100 bits 5-7 = 2. À l'arrivée,
  ces deux champs reviennent à 0, et la hauteur et l'azimut (octets 28 à 43) valent le point visé à
  `‹tolérance montée›` près, suivi arrêté.
- **Ce qu'un autre client peut y faire** : ce qu'il peut faire à `:MS#` (§ 4.8), et remplacer la
  cible en hauteur-azimut entre la pose de Cyclops et son `:MA#` (§ 4.11).

### 4.13 `:A0,r<n>#` — ouvrir la séance d'alignement

- **Forme canonique de Cyclops** : `:A0,r` suivi d'un chiffre n, 4 ≤ n ≤ 7, puis `#`. La trame fait
  7 octets.
  - Le firmware accepte 3 ≤ n ≤ 9 (`Command_A.cpp:57-78` ; `TeenAstroCoordConv.hpp:48-57`).
  - n = 3 se clôt par l'ajustement progressif, pas par l'ajustement à six paramètres
    (`Command_A.cpp:100-113`).
  - Au-delà de 7, le numéro d'étoile de `:GXAS#` ne tient pas sur ses 3 bits
    (`Command_GX.cpp:246`) : les étoiles 8 et 9 se relisent 0 et 1, comme une monture hors séance
    ou à sa première étoile. Cyclops lit l'avancement de la séance là.
- **Lecture par la carte.** Après `,r`, exactement un chiffre, puis la fin de la trame
  (`Command_A.cpp:63-70`) : cette trame-ci contrôle sa fin, contrairement à la règle du § 2.1.
- **Réponse** : `1` (`Command_A.cpp:176`). **Refus** : aucun sous la forme canonique. Une forme
  altérée, ou n hors de 3…9, est refusée **sans réponse** (`Command_A.cpp:139-141`) [test
  `a0_with_n_outside_3_to_9_is_refused_in_silence`].
- **Aucune garde.** La carte l'accepte parquée, en goto, en guidage : `Command_A.cpp:133-178` ne lit
  aucun état. En goto, sa synchronisation sur la maison est sautée
  (`MountParkHomeController.cpp:283`), mais tout le reste a lieu, et elle répond `1` [test
  `a0_during_a_goto_opens_a_session_without_its_sync_at_home`]. La garde est à Cyclops : aucun goto,
  aucun guidage, non parqué, relus avant.
- **Effets de bord**, dans l'ordre (`Command_A.cpp:157-176`).
  - **Le modèle est effacé, en RAM et en EEPROM.** `initTransformation(true)` vide le modèle, ses
    étoiles, son RMS et ses termes, et remet le modèle synthétique. Si un modèle était enregistré,
    elle écrit « non valide » à l'EEPROM, pour lui et pour ses termes de tête (`EEPROM.cpp:286-304,
    329-341`). Les flottants de la matrice restent à l'EEPROM, sans le drapeau qui les fait relire
    [test `a0_and_ab_erase_the_saved_model`].
  - **La monture est synchronisée sur la maison**, sans bouger (`MountParkHomeController.cpp:281-306`) :
    la position devient la maison ; **la cible en AD/Dec et la cible en hauteur-azimut passent à
    0/0** ; l'erreur est effacée, le guidage interrompu, le parc levé, le suivi arrêté, « à la
    maison » posé. **Jusqu'au `:A1#`, la position que rapporte `:GXAS#` est celle de la maison, pas
    celle du tube.** La cible d'un autre client est perdue : la construction ne la préserve pas.
  - Les moteurs sont activés ; la boucle attend 10 ms (`Command_A.cpp:166-167`).
  - **Le suivi démarre** si les moteurs sont actifs (`Command_A.cpp:168-169`), avec la grâce de
    10 s et l'effacement de « à la maison » (§ 4.7). [I] Ses vitesses sont celles de la position
    crue, la maison, jusqu'à ce que `:A1#` resynchronise la monture : entre les deux, le tube suit
    le ciel avec les vitesses d'un autre point.
  - La séance s'ouvre : phase « choix », étoile 1, n étoiles, séance par étoiles
    (`Command_A.cpp:170-175`).
  - Une séance `:AA#` ouverte n'est pas fermée (H8).
- **EEPROM** : l'effacement ci-dessus. La synchronisation sur la maison réécrit aussi l'état de
  parc par `XEEPROM.update` (`MountParkHomeController.cpp:294`), qui appelle `EEPROM.update` du cœur
  (`XEEPROM.hpp:153`). [I] Le cœur Teensyduino, absent du dépôt, n'écrit par `update` que si l'octet
  change, comme le veut l'interface Arduino : rien sur une monture non parquée.
- **Relecture** : `:GXAS#` : octet 100 bits 0-1 = 1 et bits 2-4 = 1 (phase « choix », étoile 1),
  octet 1 bit 3 = 0, octet 99 = 0, cible à 0/0, octet 0 bit 0 = 1 ; `:GXAn#` répond `0#` [test
  `the_a0_session_closes_on_a_valid_model`].
- **Ce qu'un autre client peut y faire** : ouvrir sa propre séance par-dessus (`:A0…#`, `:A*…#`,
  `:AA#`, `:AC#`), l'abandonner (`:AB#`), y envoyer une étoile (§ 4.14), faire un goto ou un sync
  pendant (§ 4.7). Tout cela se voit à l'octet 100 et à `:GXAn#`, sauf la cible changée entre la pose
  de Cyclops et son étoile (§ 4.14).

### 4.14 `:A<k>#` — enregistrer l'étoile k

- **Forme** : `:A` suivi d'un chiffre k, puis `#`, 4 octets. Cyclops émet k = 1 à n, dans l'ordre,
  chacun une fois, et seulement dans une séance qu'il vient d'ouvrir dans la même procédure.
- **Lecture par la carte.** Seul `command[1]` est lu : la fin de la trame n'est pas contrôlée
  (§ 2.1). **k n'est comparé à rien** (`Command_A.cpp:237`) : un `:A2#` envoyé deux fois ajoute deux
  étoiles, et seul le numéro rapporté change avec k.
- **L'étoile** est la cible en AD/Dec, convertie en hauteur et azimut au temps sidéral de la carte à
  l'exécution (`Command_A.cpp:238-247`). Elle est retenue sans réfraction, et synchronisée avec la
  réfraction `forGoto`, coupée par H5. Cyclops pose donc, avant chaque `:A<k>#`, la position du tube
  à cet instant (§ 6.6).
- **Réponse** : `1` (`Command_A.cpp:311`). **Refus, sans réponse** : `:A3#` hors d'une séance par
  étoiles (`Command_A.cpp:251-257`), et rien d'autre. **Aucune garde** : la carte l'accepte hors
  séance, après une clôture, en goto, parquée (`Command_A.cpp:228-313` ne lit aucun état).
- **Effets de bord dans une séance `:A0,r<n>#`.**
  - **k = 1, la première étoile : la monture est synchronisée sur l'étoile**, comme par `:CM#` mais
    à travers la hauteur et l'azimut (`Command_A.cpp:259-264` ; `MountGotoSync.cpp:124-129`). C'est
    ce qui remplace la maison de `:A0` par la vraie position du tube : la maison n'atteint jamais le
    modèle [test `the_a0_session_closes_on_a_valid_model`].
  - **k ≥ 2 : aucune synchronisation.** L'étoile est enregistrée contre les axes là où ils sont
    (`Command_A.cpp:265-273`). Les deux premières étoiles amorcent le modèle à deux étoiles.
  - **3 ≤ k < n : un ajustement progressif** précède la réponse (`Command_A.cpp:274-291`) : le
    modèle, le RMS (`:GXAr#`) et les termes (`:GXAf#`) changent. La position rapportée change avec
    le modèle ; les axes ne bougent pas.
  - **k < n** : phase « choix », étoile k + 1 (`Command_A.cpp:292-293`). **L'octet 1 bit 3 suit
    l'état « prêt » du modèle** (`Command_A.cpp:294`) : 0 après la première étoile, **1 dès la
    deuxième**, séance ouverte [test `the_model_reads_valid_from_the_second_star_of_an_open_session`].
    Seul, ce bit ne dit donc pas qu'une séance est close.
  - **k = n : la clôture** (`Command_A.cpp:295-305, 82-124`). L'ajustement à six paramètres porte
    sur les n étoiles ; le modèle est déclaré valide, la phase revient au repos, l'étoile à 0. La
    réponse ne part qu'après l'ajustement, plus long qu'une étoile (`Command_A.cpp:96-97`)
    [carte 13]. Aucune synchronisation après un ajustement réussi ; s'il échoue, voir § 4.17.
  - Dans tous les cas, le push-to est coupé (`Command_A.cpp:310`).
- **Après la clôture, la séance reste armée.** Le marqueur de séance par étoiles n'est remis à zéro
  que par `initTransformation` (`EEPROM.cpp:294`). Un `:A<k>#` envoyé après la clôture est accepté,
  ajoute une étoile, réajuste et **change le modèle validé** ; l'octet 100 remontre une séance
  (phase « choix », étoile k + 1) [test `a_stray_star_after_closure_changes_the_model`].
- **Hors de toute séance par étoiles** (après un redémarrage, ou un `:AB#`), `:A<k>#`, k ≠ 3,
  synchronise la monture sur la cible s'il n'y a ni référence ni étoile, et ouvre une séance à deux
  étoiles que le `:A<k>#` suivant ferme (`Command_A.cpp:259-309`) ; `:A3#` y est refusé sans
  réponse [test `a3_outside_a_star_session_is_refused_in_silence`].
- **EEPROM** : aucune écriture (`Command_A.cpp:228-313` ; l'ajustement, `EEPROM.cpp:385-393`).
- **Relecture** : `:GXAn#` vaut k (`Command_GX.cpp:302-305`) ; `:GXAS#` octet 100 = phase
  « choix », étoile k + 1 si k < n, phase au repos et étoile 0 si k = n ; l'octet 1 bit 3 comme
  ci-dessus ; la cible inchangée ; pour k = 1, la position vaut l'étoile à `‹tolérance sync›` près
  [test `the_a0_session_closes_on_a_valid_model`].
- **Après un délai expiré ou une réponse invalide** (D4), `:GXAn#` dit si l'étoile est entrée. Un
  `:A<k>#` n'est jamais renvoyé avant : renvoyé, il en ajouterait une seconde.
- **Ce qu'un autre client peut y faire** : changer la cible entre la pose de Cyclops et son
  `:A<k>#`, qui enregistre alors la cible de l'autre ; envoyer lui-même un `:A<k>#`, qui ajoute une
  étoile étrangère et se voit à `:GXAn#`.

### 4.15 `:AB#` — abandonner la séance

- **Forme** : `:AB#`, 4 octets. La fin de la trame n'est pas contrôlée.
- **Réponse** : `1`, toujours (`Command_A.cpp:355`). **Refus** : aucun. **Aucune garde**.
- **Effets de bord** (`Command_A.cpp:345-356`).
  - **Le modèle est effacé, en RAM et en EEPROM**, comme à l'ouverture (§ 4.13 ; `EEPROM.cpp:286-304`)
    [test `a0_and_ab_erase_the_saved_model`].
  - La phase revient au repos, l'étoile à 0, et une séance `:AA#` ouverte est fermée
    (`autoAlignmentBySync`, `Command_A.cpp:354`).
  - **Aucune synchronisation** : les axes, les deux cibles, le suivi et le goto ne changent pas. La
    position rapportée change, parce que le modèle est redevenu le modèle synthétique.
  - Une monture abandonnée est sans modèle, en RAM comme en EEPROM, jusqu'à une nouvelle séance.
- **EEPROM** : « non valide » pour le modèle et ses termes de tête, si un modèle était enregistré.
- **Relecture** : `:GXAS#` octet 100 bits 0-4 = 0 et octet 1 bit 3 = 0 ; `:GXAn#` répond `0#`.
- **Ce qu'un autre client peut y faire** : envoyer lui-même `:AB#` dans la séance de Cyclops. Cela se
  voit : phase au repos, `:GXAn#` à 0, modèle non valide.

### 4.16 `:AW#` — enregistrer le modèle

- **Forme** : `:AW#`, 4 octets. La fin de la trame n'est pas contrôlée.
- **Réponse** : `1`, toujours (`Command_A.cpp:357-361`). **Refus** : aucun. **Aucune garde.**
- **Effets de bord.** `saveAlignModel` écrit **l'état de la RAM tel qu'il est** : le drapeau « modèle
  valide » (l'octet 1 bit 3), la matrice, les termes de tête et leur validité
  (`EEPROM.cpp:395-424`). Rien d'autre.
  - **Sur un modèle valide**, le modèle est enregistré, et revient valide au redémarrage
    (`EEPROM.cpp:305-327`) [test `the_accepted_model_comes_back_valid_after_a_restart`]. Seuls la
    matrice et les termes de tête reviennent : après un redémarrage, `:GXAn#` répond `0#`, `:GXAr#`
    `0.000000#` et `:GXAf#` `---#`.
  - **Sur un modèle non valide**, il écrit « non valide » et met la matrice et les termes à zéro :
    il efface ce qui était enregistré [test `aw_on_a_model_not_valid_saves_no_model`]. [I] Sur le
    fil, cet état ne suit qu'une ouverture ou un abandon de séance, ou un changement de site ou de
    réglage, qui ont déjà effacé le modèle enregistré : tous les chemins qui rendent le modèle non
    valide passent par `initTransformation(true)` (`EEPROM.cpp:286-304`), sauf la séance par
    étoiles elle-même, ouverte par l'un d'eux (`Command_A.cpp:294`).
  - **Le piège est l'inverse** : dans une séance ouverte, l'octet 1 bit 3 vaut 1 dès la deuxième
    étoile (§ 4.14). Un `:AW#` y enregistre le modèle à deux étoiles d'une séance inachevée. C'est
    pourquoi `:AW#` ne s'émet qu'après l'acceptation du § 4.17.
- **EEPROM** : la matrice, 36 octets, le drapeau « valide », et le bloc des termes de tête, 13
  octets (`EEPROM_address.h:116-144`). [carte 14] pour la durée de l'écriture.
- **Relecture** : **aucune sur le fil.** Aucune commande du jeu fermé ne lit l'EEPROM ; seul un
  redémarrage de la carte montre ce qui a été enregistré, à l'octet 1 bit 3. Cyclops ne provoque pas
  de redémarrage (§ 8).
- **Ce qu'un autre client peut y faire** : envoyer `:AW#` pendant la séance de Cyclops, qui enregistre
  alors un modèle inachevé ; définir la position de parc (`:hQ#`), qui enregistre aussi le modèle de
  la RAM (`Command_h.cpp:52-54` ; `MountParkHomeController.cpp:31-50`). Parquer (`:hP#`) n'enregistre
  rien.

### 4.17 `:GXAn#`, `:GXAr#`, `:GXAf#` — juger le modèle

- **Forme** : 6 octets chacune. Ce sont des lectures pures : aucun effet de bord, aucune écriture
  EEPROM (`Command_GX.cpp:261-370`).
- **`:GXAn#`** : le nombre d'étoiles retenues dans la séance en cours ou la dernière, en `%d#`
  (`Command_GX.cpp:302-305`). Il vaut k après `:A<k>#` dans une séance `:A0,r<n>#`, n après la
  clôture, 0 après `:A0,r<n>#` et `:AB#`, et 0 au redémarrage.
- **`:GXAr#`** : le RMS des résidus du dernier ajustement, en secondes d'arc, en `%f#`
  (`Command_GX.cpp:298-301`). Il vaut 0 jusqu'à la troisième étoile, puis celui de l'ajustement
  progressif, puis, à la clôture, celui de l'ajustement à six paramètres ; 0 au redémarrage.
  - Il est borné : c'est la moyenne quadratique d'angles d'au plus π (`TeenAstroCoordConv.cpp:743-818`),
    soit au plus 648 000″, et 14 caractères au plus.
  - [I] Un ajustement dégénéré peut le rendre non fini, `nan#`. Cyclops tient toute valeur non finie
    pour un refus.
- **`:GXAf#`** : les termes de tête que le dernier ajustement a résolus, `C` (collimation), `P`
  (non-perpendicularité), `I` (index de l'axe 2), un tiret pour chaque terme laissé à zéro, puis `#`
  (`Command_GX.cpp:331-340` ; `TeenAstroCoordConv.cpp:833-835`). Un tiret dit que la répartition
  des étoiles ne séparait pas ce terme des autres (`TeenAstroCoordConv.cpp:502-552, 720-732`).
  - `C` demande au moins trois étoiles de chaque côté du pôle (`TeenAstroCoordConv.cpp:723-731` ;
    `TeenAstroCoordConv.hpp:198-215`). [I] En alt-az, l'axe 2 ne passe jamais au-delà de ±90°, et
    `C` n'apparaît pas : la réponse est `-PI#`, `-P-#`, `--I#` ou `---#`.
  - Au redémarrage, `---#`.
- **Ce que dit le fil quand l'ajustement final échoue.** Si l'ajustement à six paramètres échoue à la
  clôture, le firmware revient au modèle à deux étoiles, synchronise la monture sur la dernière
  étoile, et déclare le modèle valide quand même (`Command_A.cpp:98-120`). `:GXAn#` vaut n,
  `:GXAr#` et `:GXAf#` gardent les valeurs du dernier ajustement progressif, ou 0 et `---#` faute
  d'en avoir eu. **Rien sur le fil ne distingue cette clôture d'un succès**, sauf le saut de position
  de la synchronisation. [I] À la clôture d'une séance `:A0,r<n>#`, n ≥ 4, cet échec n'arrive pas :
  `fitRigidWork` ne refuse que faute d'un modèle prêt ou d'étoiles, ou si aucune itération n'a été
  notée (`TeenAstroCoordConv.cpp:700-704, 820-821`), et la première l'est toujours
  (`TeenAstroCoordConv.cpp:743-755`). L'échec qui reste possible est un RMS non fini, que `:GXAr#`
  montre.
- **L'acceptation d'une séance**, ce que le fil permet de juger avant `:AW#`, dans l'ordre, après la
  réponse de `:A<n>#` :
  1. `:GXAS#` : octet 100 bits 0-4 = 0, la séance close, **et** octet 1 bit 3 = 1, le modèle valide ;
  2. `:GXAn#` = n : aucune étoile perdue ni ajoutée ;
  3. `:GXAr#` fini, et au plus `‹RMS max›` ;
  4. `:GXAf#` = **`-PI#`, la valeur attendue** : en alt-az, `C` n'est jamais résolu, et `P` et `I`
     le sont quand la répartition des étoiles les sépare. Un tiret veut dire que le modèle tient ce
     terme à zéro faute d'étoiles qui le montrent : la répartition est à revoir [test
     `the_a0_session_closes_on_a_valid_model`, quatre étoiles réparties en azimut et en hauteur].

  Le nombre d'étoiles, le RMS et les termes résolus ne survivent pas à un redémarrage : après, seul
  l'octet 1 bit 3 dit qu'un modèle a été enregistré.

## 5. La lecture d'état : `:GXAS#`

### 5.1 Ce qu'elle coûte

- **Sur la ligne** : 6 octets envoyés et 137 reçus, soit 143 × 10 / 57 600 ≈ **24,8 ms**.
- **Sur la carte.**
  - Le paquet est calculé dans la boucle, transformations de coordonnées comprises
    (`Command_GX.cpp:82-259`).
  - Si un focuser est détecté (octet 5 bit 4), la carte l'interroge et attend 20 ms de plus, boucle
    bloquée (`Command_GX.cpp:201-227`).
  - Si l'envoi des 137 octets bloque aussi la boucle, cela dépend du tampon d'émission du cœur
    Teensyduino [carte 3].
- **Effet de bord.** La lecture fait avancer la phase d'alignement rapportée : de « choix » à
  « pointage » pendant un goto, puis à « recentrage » après (`Command_GX.cpp:236-245`).
  - Aucune garde ne lit cette phase. Ses seuls lecteurs sont `:GXAS#` lui-même et l'abandon d'un
    goto (`MountMoveTo.cpp:118-119`).
  - Lire `:GXAS#` change donc ce que voient les autres clients, pas ce que fait la monture.
- **EEPROM** : aucune écriture.

### 5.2 L'encodage, et comment le valider

- **Encodage.** Le paquet fait 102 octets, encodés en base64 standard (`A-Z a-z 0-9 + /`), en
  136 caractères sans `=` final, puisque 102 est un multiple de 3. Le `#` suit
  (`Command_GX.cpp:51-68, 257-258`).
- **Somme de contrôle** : l'octet 101 vaut le XOR des octets 0 à 100 (`Command_GX.cpp:252-254`).
- **Validation par Cyclops**, dans l'ordre :
  1. exactement 136 caractères de l'alphabet, puis `#` ;
  2. le décodage donne 102 octets ;
  3. le XOR des octets 0 à 100 égale l'octet 101 [test `deg_s07_gxas_somme_fausse`].

  C'est le contrôle de la raquette
  (`libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:379-410`). [I] Un XOR détecte toute
  erreur sur un seul octet, mais pas deux erreurs qui se compensent. Cyclops ajoute donc un
  contrôle de vraisemblance : les `double` sont finis, et dans leur domaine.
- **Nombres.** Les `double` sont des binary64 petit-boutistes, copiés tels quels de la mémoire
  (`Command_GX.cpp:40, 70-73`). [I] Le microcontrôleur de la carte est petit-boutiste. Les entiers
  multi-octets sont petit-boutistes (`Command_GX.cpp:195-198`).
- **Cohérence.** [I] Les champs sont calculés l'un après l'autre, pendant que les interruptions
  continuent de faire avancer les axes. Le paquet n'est donc pas un instantané au sens strict, mais
  les écarts entre champs restent de l'ordre d'un pas.

### 5.3 La disposition des octets

La colonne « Cyclops » marque ce que Cyclops utilise. Le reste est donné pour la fausse monture, qui
doit produire le paquet entier. Les lignes citées sont dans `Command_GX.cpp`.

| Octets | Contenu | Valeurs | Cyclops | Source |
|---|---|---|---|---|
| 0, bit 0 | suivi actif | 0/1 | oui | 89-95 |
| 0, bit 1 | goto en cours, attente comprise | 0/1 | oui | 75-80, 90 |
| 0, bits 2-3 | mode de suivi | 0 sidéral, 1 solaire, 2 lunaire, 3 cible (`MountTypes.h:45`) | oui | 91, 95 |
| 0, bits 4-5 | parc | 0 non parqué, 1 en cours, 2 parqué (`MountTypes.h:26`) | oui | 92, 95 |
| 0, bit 6 | à la maison | 0/1 | oui | 93, 95 |
| 0, bit 7 | côté de pilier | 1 si au-delà du pôle | oui | 94-95 |
| 1, bits 0-2 | vitesse de rappel choisie | 0-4 | non | 98, 106 |
| 1, bit 3 | modèle d'alignement valide ; dans une séance par étoiles, 1 dès la deuxième étoile (§ 4.14) | 0/1 | oui | 99, 106 |
| 1, bits 4-6 | type de monture | 0 indéfini, 1 allemande, 2 fourche, 3 alt-az, 4 fourche alt-az | oui (H3) | 100-106 |
| 1, bit 7 | spirale en cours | 0/1 | oui (§ 6.2) | 105-106 |
| 2, bits 0-1 | guidage axe 1 | 0 rien, 1 avant, 2 arrière, 3 freinage | oui : la liaison le lit et le publie (étude E10 § 5.2) | 109-112, 130 |
| 2, bits 2-3 | guidage axe 2 | idem, sens selon le côté de pilier | oui : la liaison le lit et le publie (étude E10 § 5.2) | 114-126, 130 |
| 2, bits 4-5 | compensation de suivi | 1 AD seule, 2 deux axes | non | 127, 130 |
| 2, bit 6 | défaut moteur | toujours 0 : le drapeau n'est jamais écrit (`Axis.hpp:12`) | non | 128, 130 |
| 2, bit 7 | guidage par impulsion | 0/1 | oui : la liaison le lit et le publie (étude E10 § 5.2) | 129-130 |
| 3, bits 0-4 | GNSS : présent, valide, heure, lieu, HDOP ; hors de la maison et du parc, les bits 1-4 à 0, le bit 0 reste (H7) | drapeaux | oui (H7, avant tout mouvement) | 133-141 |
| 3, bits 5-7 | état de guidage | 0 aucun, 1 impulsion, 2 ST4, 3 boutons, 4 vitesse d'axe (`MountTypes.h:47`) | oui ; la liaison le publie avec l'octet 2 bits 0-3 et 7, l'état de guidage entier | 142-143 |
| 4 | dernière erreur | 0 aucune, 1 défaut moteur, 2 hauteur, 3 capteur de limite, 4 axe 1, 5 axe 2, 6 sous le pôle, 7 méridien (`MountTypes.h:30-39`) ; 1 et 3 ne sont jamais levés (§ 4.8) | oui | 146 |
| 5, bit 0 | codeurs activés | 0/1 | oui (H6) | 150, 156 |
| 5, bit 1 | codeurs en calibration | 0/1 | non | 151-152 |
| 5, bit 2 | push-to actif | 0/1 | oui (H6) | 153 |
| 5, bit 3 | moteurs activés | 0/1 | oui (H4) | 154 |
| 5, bit 4 | focuser détecté | 0/1 | oui (coût, § 5.1) | 155 |
| 6 à 11 | heure UTC : heure, minute, seconde, mois, jour, année modulo 100 | entiers | oui | 159-168 |
| 12-19 | AD du pointage, en heures (réfraction `forGoto`) | `double` | oui | 172-173, 183 |
| 20-27 | Dec du pointage, en degrés | `double` | oui | 174, 184 |
| 28-35 | hauteur, en degrés, dans le repère du modèle courant (réfraction `forTracking`) | `double` | oui | 175-176, 185 |
| 36-43 | azimut, en degrés, dans [0, 360), dans le repère du modèle courant | `double` | oui | 177, 186 |
| 44-51 | temps sidéral local, en heures | `double` | oui | 178, 187 |
| 52-59 | AD de la cible, en heures (AD en degrés ÷ 15) | `double` | oui | 179, 188 |
| 60-67 | Dec de la cible, en degrés | `double` | oui | 180, 189 |
| 68-75 | ρ = 1 − vitesse en angle horaire | `double` | oui | 181, 190 |
| 76-83 | δ, le décalage de vitesse en Dec | `double` | oui | 182, 191 |
| 84-91 | vitesses enregistrées, AD et Dec | 2 × `int32` | non | 195-198 |
| 92-97 | focuser : position (`uint32`), vitesse (`uint16`) ; 0 sans focuser | entiers | non | 200-227 |
| 98 | décalage horaire × 10 (heures à ajouter à l'heure locale pour obtenir l'UTC) | `int8` | non | 229 ; `Command_S.cpp:129-131` |
| 99 | références d'alignement : 0 ou 1 seulement, le compteur repasse à 0 dans l'appel qui le porte à 2 (`libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:97-123, 245-265`) [test `point_08_an_open_aa_session_absorbs_the_next_two_syncs`] | 0-1 | oui (§ 6.2) | 232 |
| 100, bits 0-1 | phase d'alignement : 0 repos, 1 choix, 2 pointage, 3 recentrage (`MountAlignment.h:9-14`) | 0-3 | oui (§§ 4.13, 6.2) | 237-246 |
| 100, bits 2-4 | numéro d'étoile d'alignement, sur 3 bits | 0-7 | oui (§§ 4.13, 4.14) | 246 |
| 100, bits 5-7 | état de goto | 0 aucun, 1 équatorial, 2 azimut-hauteur, 3 retournement (`libraries/TeenAstroCommandDef/src/CommandEnums.h:77-84`) | oui | 247 |
| 101 | XOR des octets 0 à 100 | | oui | 252-254 |

**L'heure, tirée de ce paquet** (H7) :
- **L'UTC** vient de l'horloge temps réel de la carte, à la seconde (`TelTimer.hpp:62-71, 89-92`).
  L'année est sur deux chiffres : le siècle est à la charge de Cyclops.
- **Le temps sidéral local** se compte en centièmes de seconde sidérale (`TelTimer.hpp:125-131`).
  Il est calculé comme GAST − longitude/15, longitude positive à l'ouest (`TelTimer.hpp:303-343`).
  C'est un temps sidéral apparent, avec une équation des équinoxes approchée
  (`TelTimer.hpp:323-329`).
- [I] Le paquet est calculé avant d'être émis. L'instant qu'il décrit précède donc la fin de sa
  réception d'au moins 23,8 ms, la durée de ligne de la réponse.
- **Ce que Cyclops publie** : la date et l'heure UTC des octets 6 à 11, et le lieu de `:Gtf#`
  et `:Ggf#` (§ 4.2) ; il ne les propage pas au Pi (H7). L'UTC n'a pas de fraction de seconde : une
  horloge qui s'y comparerait, ou s'y calerait, ne le ferait qu'à une seconde près, au mieux [I : la
  seconde change à un instant que le paquet ne dit pas]. Ce qu'en dit
  le GNSS de la carte est l'octet 3, lu avant tout mouvement (H7). Le décalage horaire (octet 98)
  ne sert pas : l'UTC est donnée telle quelle.

## 6. Composer les commandes

Ces séquences montrent comment le jeu fermé couvre les besoins, et à quel endroit chaque
vérification tombe. Elles ne fixent pas la politique de Cyclops : seuils, reprises, et quoi faire
d'une dégradation. Chaque échange suit D1 à D4. Le § 6.4 dit en plus ce que la liaison garantit
autour du décalage de vitesse, le bail et la marque « en vol », parce que ce sont eux qui bornent
ce qu'un décalage de vitesse orphelin laisse dans la carte (G4 de la dégradation) : la politique de
la tenue reste à la dégradation (§ 5.11).

### 6.1 Ouverture de session

C'est D5 (§ 2.5). Si une hypothèse de H1, H4, H5 ou H6 est fausse, Cyclops n'émet aucune
commande d'écriture, avec trois exceptions, qui défont ce que Cyclops vient lui-même de poser quand
une hypothèse tombe en cours de séquence ou de tenue :
- **la restauration d'une cible** qu'il vient de remplacer (§ 6.2, étape 6 ; § 6.3, après un
  recadrage). `:SrL` et `:SdL` posent
  la cible telle quelle, sans dépendre de H4 à H6 (`Command_S.cpp:91-100, 240-249`) ;
- **l'abandon de sa propre séance d'alignement** (§ 4.15), pour n'en laisser aucune ouverte.
  `:AB#` n'a aucune garde (`Command_A.cpp:345-356`) ;
- **l'annulation de son propre décalage de vitesse** (§ 6.4, étape 3), pour n'en laisser aucun
  appliqué [test `deg_s72_annulation_permise_sous_une_hypothese_rompue`]. `:SXRr` n'a aucune garde (`Command_SX.cpp:279-295`) ; `:SXRd` répond `0` sans rien
  changer si la compensation n'est pas sur deux axes (`Command_SX.cpp:305-322`), ce qui, hors
  alt-az (H3), laisse δ tel qu'il était et se voit à la relecture.

Le type de monture (H3) n'est pas dans cette liste : lu et publié, il ne bloque rien (§ 1).

Sous H1 fausse, rien ne s'écrit : H1 ne peut pas tomber en session sans un redémarrage de la carte,
qui efface la cible et la séance (§ 7).

Cette règle est celle du pointage. La voie de l'utilisateur et le relais de la raquette suivent le
§ 0 (« Une hypothèse fausse »).

### 6.2 Le sync qui préserve la cible d'un autre client

La cible est unique et partagée, et le sync passe par une pose de cible qui la remplace (§ 4.5).
Pour que l'erreur de guidage se mesure encore contre la cible d'un autre client, Cyclops la relit
avant, et la repose après. C'est aussi le recalage d'OPM (§ 6.8).

**C'est l'opération `mount.sync` de la liaison** (`7_Docs/contrat-socket-liaison.md` § 4.6),
écrite avant son code (#328 ; briques P3c à P3f). La liaison joue la séquence entière, de sa
première trame à sa dernière, restauration comprise, et **toute garde qui porte sur l'état de la
monture**, même celles qui durent au-delà de l'opération [arbitrage de l'architecte, 2026-10-18,
E12-1]. Le pointage lui donne P, la fenêtre de pose de la trame résolue et la sorte de séquence
(`initial`, `corrective`) ; il ne construit aucune trame. La dégradation (§ 4.3) encadre ces
étapes de son étape 0 (D5, ci-dessus), de son étape 8 et de son étape 9. **Refusée veut dire que
rien n'a été écrit** ; une fois une écriture partie, la liaison va au bout, restauration comprise,
et rend ce qu'elle a fait et défait.

1. **`:GXAS#` valide et récent.** Les préconditions sont :
   - non parqué (octet 0 bits 4-5 = 0) ;
   - aucun goto, attente comprise (octet 0 bit 1 = 0 et octet 100 bits 5-7 = 0) ;
   - aucun guidage (octet 3 bits 5-7 = 0) ;
   - **aucune spirale** (octet 1 bit 7 = 0) : la spirale bouge la monture, et à son premier tour elle
     n'a pas encore d'état de guidage, si bien que `:CM#` serait accepté en mouvement
     (`MountQueriesTracking.cpp:498-507` ; `Command_M.cpp:288-300`) ;
   - **erreur nulle** (octet 4 = 0) : la carte se tient elle-même pour en défaut, et une erreur de
     limite suit un arrêt du suivi par la sécurité ;
   - **aucune séance d'alignement visible** (octet 99 = 0 et octet 100 bits 0-4 = 0) : une référence
     prise attend une seconde étoile, que le sync fournirait dans une séance `:AA#`
     (`Command_C.cpp:31-43`), et un sync dans une séance par étoiles en déplace l'origine (§ 4.7) ;
   - **la monture immobile hors suivi depuis la pose** de l'image résolue : toutes les lectures
     `:GXAS#` de la liaison, de celle qui précède la pose à celle-ci, s'accordent en position à
     `‹tolérance stabilité›` près, en AD/Dec (octets 12 à 27) si le suivi tourne, en hauteur-azimut
     (octets 28 à 43) s'il est arrêté ; le suivi est le même à toutes ; aucune ne montre de décalage
     de vitesse non nul (octets 68 et 76) ; et le temps sidéral de la carte (octets 44 à 51) avance
     comme l'horloge monotone de Cyclops, à `‹tolérance horloge›` près. Sinon la résolution ne
     décrit plus le tube. **Les lectures qui encadrent la pose, c'est la liaison qui les choisit et
     qui juge** : elle garde un historique daté de ses lectures, à l'envoi et à la réception, et le
     compare à la fenêtre de pose que porte la trame (dégradation § 4.2) [arbitrage de l'architecte,
     2026-10-18, E12-2].

   **Le suivi peut être arrêté** : la précondition P6 de la dégradation est retirée (§ 0), et le sync
   démarre alors le suivi (§ 4.7). Cyclops note la cible T0 (octets 52 à 67), le côté de pilier
   (octet 0 bit 7), le modèle (octet 1 bit 3) et les références (octet 99).

   **La marque « sync en vol »** [arbitrage de l'architecte, 2026-10-18, E12-8]. La liaison écrit
   alors sous `/run`, par écriture atomique (fichier temporaire, `fsync`, renommage), T0, P et le
   texte exact des trames qu'elle va envoyer, puis **relit `:GXAS#`** : la cible doit encore valoir
   T0, et les préconditions tenir, sinon elle abandonne sans rien poser. L'écriture de la marque
   tombe ainsi entre deux lectures, jamais entre une lecture et l'écriture qui en dépend
   (dégradation, R-fraîcheur), et c'est de cette relecture que part l'étape 2. La marque est
   effacée à la fin de l'étape 7, ou de l'abandon. Avec elle, une liaison relancée en pleine séquence
   restaure T0 à son ouverture (dégradation § 4.4). Ce n'est ni la marque « en vol » du décalage de
   vitesse (§ 6.4), ni la marque de séance d'OPM (dégradation § 4.7), dont elle ne prend pas le nom.
2. **`:SrL` puis `:SdL`** avec la position posée P. Chacun doit répondre `1`. Les valeurs canoniques
   sont toujours dans les bornes de la carte (`Command_S.cpp:95, 244`) : un `0` n'est jamais un vrai
   refus, il vient d'une trame ou d'une réponse altérée, et c'est une réponse invalide (D4). Toute
   autre issue que `1` arrête la séquence. Après le `:GXAS#` de D4, Cyclops restaure T0 (étape 6) si
   la cible relue est à lui (étape 3). Un `1` ne prouve pas la pose : une lettre changée en route
   répond aussi `1` (§§ 4.5, 4.6).
3. **`:GXAS#`.** La cible relue vaut P, et les préconditions de l'étape 1 tiennent toujours.
   - C'est ce qui attrape une trame `:SrL` ou `:SdL` altérée en route, mais acceptée (§ 4.5).
   - **À qui est une cible relue.** Cyclops calcule E, l'ensemble des cibles que la carte peut tenir
     après ses écritures de la séquence quand au plus une de ces trames a subi une altération : un
     octet perdu, un octet changé, ou une troncature suivie de la trame suivante. E s'obtient en
     rejouant la lecture de la carte (`strtod` sans test de fin, puis les bornes ;
     `Command_S.cpp:91-100, 240-249`) sur chaque variante : il est fini. Une cible dans E est **à
     Cyclops** : personne d'autre ne l'a écrite. Une cible hors de E et autre que T0 est **à un autre
     client**. E(P) se calcule avant la première trame, E(T0) après les écritures de l'étape 6 : aucun
     calcul de E ne s'intercale entre une lecture et l'écriture qui en dépend [arbitrage de
     l'architecte, 2026-10-18, E12-9]. E ne contient que des cibles : une lettre de commande changée
     en route en sort (§ 2.1 ; dégradation, R15).
   - Une cible à Cyclops autre que P, ou des préconditions perdues : Cyclops restaure T0
     (étapes 6 et 7), puis abandonne. Une cible à un autre client : Cyclops abandonne sans y toucher.
4. **`:CM#`.** Juste avant de l'écrire, et au retour de l'écriture, la liaison vérifie l'âge de la
   résolution, compté comme le dit le contrat caméra/solveur (`7_Docs/contrat-camera-solveur.md`
   § 2.4), contre `‹âge max›` (dégradation, G3) [arbitrage de l'architecte, 2026-10-18, E12-3]. La
   réponse attendue est `N/A#`. Rien ne veut dire un refus ou une réponse perdue : l'étape 5 tranche.
5. **`:GXAS#`.**
   - **La position vaut P** (`‹tolérance sync›`) : le sync est fait.
   - **La position ne vaut pas P, et `:CM#` n'a rien répondu** : le sync a été refusé, parce que
     l'état a changé entre les étapes 3 et 4. Rien n'a bougé.
   - **La cible relue ne vaut plus P** : un autre client l'a remplacée pendant la séquence. Si la
     position vaut cette nouvelle cible, le sync s'est fait sur la cible de l'autre client. La
     monture est alors mal synchronisée, et seule une nouvelle résolution peut la corriger. La
     cible de l'autre client est sa cible courante : Cyclops ne restaure pas T0. Un `:CM#` changé en
     `:CU#` en route a le même aspect (§ 4.7) : la cible est alors la position utilisateur.
   - **Le côté de pilier a changé** : le sync a consommé une demande `:Sm…#` d'un autre client
     (§ 4.7).
   - **Le modèle ou les références ont changé** : le sync a été absorbé par une séance `:AA#`
     ouverte (H8). Les références passent de 0 à 1 au premier sync de la séance
     (`libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:105-114`), et le modèle devient
     valide au second (`Command_C.cpp:41`), où l'octet 99 revient à 0 : il ne montre que 0 et 1
     [test `point_08_an_open_aa_session_absorbs_the_next_two_syncs`]. Un second sync dans cet état
     recalculerait le modèle de la monture.
6. **Restauration : `:SrL` puis `:SdL` avec T0.** Elle n'a lieu que si la dernière lecture montre
   une cible à Cyclops (P, ou dans E). L'AD vaut l'octet 52 × 15, ramenée dans [0, 360]. Chacun doit
   répondre `1`.
7. **`:GXAS#`.** La cible relue vaut T0, à `‹tolérance cible›` près.

**Fenêtres résiduelles.** Il y en a trois, que l'on ne peut pas fermer depuis le fil : la carte
n'offre ni verrou, ni écriture conditionnelle.
- **La prise de T0** (de la relecture qui suit la marque à l'étape 2) : une cible posée par un autre
  client entre cette lecture et la pose de P est écrasée par P, puis la restauration remet T0,
  l'ancienne.
- **La restauration** (étapes 5 à 6) : une cible posée par un autre client là est écrasée par la
  restauration, et aucune relecture ne peut le voir.
- **Le sync** (étapes 3 à 4) : une cible posée par un autre client là devient la position du sync
  (étape 5).

Chacune dure deux échanges, à condition que Cyclops ne se fige pas entre les deux. **La primitive
qui les fermerait n'existe pas dans TeenAstro 1.6** : un sync, ou un goto, sur des coordonnées
passées dans la trame même, sans passer par la cible partagée. Si elle vient un jour en amont, elle
remplacera la pose et la restauration, ici et au § 6.3 ; d'ici là, les séquences s'écrivent avec le
jeu fermé du § 3.

### 6.3 Le goto de centrage

**C'est l'opération `mount.goto_target` de la liaison** (`7_Docs/contrat-socket-liaison.md`
§ 4.7), écrite avant son code (#328 ; brique P3g). Comme celle du sync, elle tient le fil de sa
première trame à sa dernière, et le pointage ne construit aucune trame.

**Où il va : la cible de la tenue** [H, 2026-10-18 ; arbitrage de l'architecte, E12-13, étude E12
§ 11.1]. Cyclops tient le tube sur la dernière position voulue par l'utilisateur, et ne va jamais
contre elle. La cible de la tenue est cette intention : la cible du dernier goto de l'utilisateur,
ou la position où il a mis le tube s'il l'a déplacé depuis (le recadrage, dégradation S93 et S94).
Le goto de centrage va toujours à elle, jamais à une plus ancienne. Le pointage la connaît, et dit
à la liaison laquelle des deux formes jouer :
- **la cible de la tenue est celle de la carte** (aucun recadrage depuis le goto) : après le sync
  et sa restauration, la cible de la carte est celle de l'autre client, qui est elle. Le goto est
  un `:MS#` vers elle, sans nouvelle commande (étapes 1 à 3, ci-dessous) ;
- **après un recadrage**, la carte garde l'ancienne cible : un `:MS#` seul ramènerait le tube vers
  elle, et le rattrapage par le décalage de vitesse est trop lent pour un grand écart
  (`‹rattrapage max›`, dégradation § 3.2). Le goto **pose C, la cible de la tenue, lance `:MS#`,
  puis restaure T0** (« Après un recadrage », ci-dessous) : retenu pour ce seul cas. Poser C sans
  restaurer prendrait sa cible à la raquette : la spec l'interdit (dégradation § 5.11).

**Vers la cible de la carte.**
1. **`:GXAS#` frais**, de moins de `‹fraîcheur›` au retour de l'écriture de `:MS#`. Les préconditions
   sont : aucun goto, attente comprise (octet 0 bit 1 = 0 et octet 100 bits 5-7 = 0) ; aucun guidage
   (octet 3 bits 5-7 = 0) ; **aucune spirale** (octet 1 bit 7 = 0) : un `:MS#` dans les 200 ms qui
   suivent `:M@…#` est accepté, et la spirale reprend à l'arrivée (§ 4.8) [test
   `ms_in_the_first_200_ms_of_a_spiral_is_accepted_and_the_spiral_resumes_after`] ; non parqué ;
   moteurs activés ; erreur nulle (octet 4 = 0).
2. **`:MS#`.** Le caractère `0` veut dire que le goto est lancé. Tout autre caractère se lit dans la
   table du § 4.8 ; un caractère hors de la table est une réponse invalide (D4).
3. **`:GXAS#`**, sur lequel l'opération est jugée : le goto relu en cours (octet 0 bit 1 = 1, octet
   100 bits 5-7 = 1), ou déjà fini et la position à la cible (§ 4.8, « Relecture »).

**L'opération n'attend pas l'arrivée** [arbitrage de l'architecte, 2026-10-18, E12-12] : elle
tiendrait le fil au-delà des 4 000 ms de la raquette portée (§ 0), quand une arrivée peut prendre
`‹durée max d'un goto›` (300 s au départ). La liaison suit ensuite **son** goto à ses lectures
périodiques, sans trame de plus, jusqu'à ce que l'octet 0 bit 1 et l'octet 100 bits 5-7 reviennent
à 0, et publie l'arrivée, avec l'écart de la position relue à la cible. Elle ne la juge pas :
vérifier la position contre la cible, à `‹tolérance centrage›` près, et borner l'attente par
`‹durée max d'un goto›`, sont au pointage (dégradation S66, S67). Elle n'envoie jamais `:Q#`
(§ 8). Un `:MS#` sans réponse ou à réponse invalide, suivi d'un `:GXAS#` qui montre le guidage
« boutons » (3) que ni le relais ni la voie ne tiennent, est un `:MS#` changé en route en
déplacement sans fin (§ 4.8) : la liaison l'arrête aussitôt par sa ligne d'arrêt (§ 13.1, `move
stop`) [arbitrage de l'architecte, 2026-10-18, E12-10].

**Après un recadrage : poser C, `:MS#`, restaurer T0.**
1. **`:GXAS#` frais**, de moins de `‹fraîcheur›` au retour de l'écriture de `:SrL` : les
   préconditions de l'étape 1 ci-dessus. La liaison note T0, la cible de la carte (octets 52 à 67).
2. **`:SrL` puis `:SdL`** avec C, sous la forme canonique (§§ 4.5, 4.6). Chacun doit répondre `1`,
   comme au § 6.2, étape 2.
3. **`:GXAS#`** : la cible relue vaut C, classée par E comme au § 6.2, étape 3, et les
   préconditions tiennent. Sinon : une cible à Cyclops est restaurée (étapes 6 et 7), une cible à un
   autre client laissée, et `:MS#` ne part pas.
4. **`:MS#`**, cette lecture de moins de `‹fraîcheur›` à son retour.
5. **`:GXAS#`** : le goto relu, comme à l'étape 3 ci-dessus.
6. **Restauration : `:SrL` puis `:SdL` avec T0**, que `:MS#` ait été accepté ou non.
7. **`:GXAS#`** : la cible relue vaut T0, à `‹tolérance cible›` près ; une cible dans l'ensemble E de
   la restauration fait recommencer les étapes 6 et 7, comme au § 6.2.

Le goto va à C, et la carte garde T0 : la carte ne lit la cible partagée qu'au lancement du goto, et
une cible posée pendant le goto change ce que `:GXAS#` lit, pas où va le goto (§ 4.8) [test
`the_goto_does_not_read_the_shared_target_after_its_start`]. Pendant le goto, `:GXAS#` relit donc T0
aux octets 52 à 67 : l'écart publié à l'arrivée est celui de la position à C, que la liaison garde.
Les fenêtres résiduelles de la prise et de la restauration sont celles du § 6.2 ; la carte n'offre
rien qui les ferme (§ 6.2, la primitive qui n'existe pas).

Le décalage de vitesse de Cyclops traverse le goto (§ 4.9) : le firmware ne le remet jamais à zéro,
c'est la politique de Cyclops qui le fait. **Dans une tenue, le grand écart** (un écart que le
décalage de vitesse ne rattrape pas) se compose ainsi [arbitrage de l'architecte, 2026-10-17,
E11-7] : **annuler le décalage de vitesse et relire l'annulation** (§ 6.4, étape 3), sans quoi le
sync n'a pas lieu — une vitesse autre que sidérale fait dériver la position rapportée, et la
monture n'est pas immobile au sens de P10 (dégradation, S24) ; puis le sync qui préserve la cible
(§ 6.2) ; puis le goto de centrage ci-dessus, vers la cible de la tenue. La suite, et le retour au
décalage de vitesse, sont à la dégradation (§ 5.11, « Le grand écart »).

### 6.4 Poser, relire, annuler un décalage de vitesse

La tenue pose un décalage de vitesse à chaque mise à jour, environ une fois par seconde, et
l'annule quand le pointage lâche ou suspend sa cible (dégradation, § 5.11). La boucle le demande à
la liaison par deux opérations [arbitrage de l'architecte, 2026-10-17, E11-13], dont la socket est
au `7_Docs/contrat-socket-liaison.md` § 4.5 : **`mount.set_rate_offset`** (ρ, δ), et
**`mount.cancel_rate_offset`**. **La liaison construit les trames**, sous la forme canonique des
§§ 4.9 et 4.10 ; la boucle n'en construit aucune. Chaque opération tient le fil de sa première
trame à sa dernière (D2 ; § 0, « sérialisation »). L'opération est écrite (ticket K4, #163 :
`4_Firmware/liaison/src/engine/rate.rs`) ; ses tests, contre la fausse monture, sont ceux de la
dégradation, S71 à S88 (`4_Firmware/liaison/tests/degradation.rs`).
*Remplace « quand elle lâche ou suspend sa cible », « Le pointage le demande » et « le pointage n'en
construit aucune » : le pointage tient la cible, la boucle pose le décalage de vitesse [décision 1
de l'architecte, 2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7].*

**Poser** (`mount.set_rate_offset`).
0. **Les gardes, rien sur le fil.** ρ et δ finis, sinon le refus `bad_request` ; |ρ| ≤ 1 et
   |δ| ≤ 15″ par seconde sidérale (`‹borne›`, § 4.9), sinon `out_of_range` ; aucune hypothèse
   fausse de H4 à H6, sinon `hypothesis_broken` (§ 6.1) — le type de monture n'en est pas une
   (H3) ; et les refus de session de la liaison [test `deg_s78_nan_refuse_rien_ne_part`] [test
   `deg_s72_annulation_permise_sous_une_hypothese_rompue`] [test
   `deg_s14_monture_allemande_publiee_sans_refus`].
1. **La marque « en vol »** [arbitrage de l'architecte, 2026-10-17, E11-2] : avant la première
   trame, la liaison écrit sous `/run` les valeurs qu'elle va poser, par écriture atomique (fichier
   temporaire, `fsync`, renommage). Toute pose porte un δ non nul (étape 2) : la marque est donc
   écrite avant chaque pose.
2. **`:SXRr,<ρ>#`**, qui répond `1`. Puis **`:SXRd,<δ>#`**, qui doit répondre `1` ; `0` dit une
   compensation qui n'est pas sur deux axes, ce qui n'arrive pas en alt-az et arrive sur une
   équatoriale compensée sur l'AD seule (H3 ; § 4.10 ; dégradation, S72) : la
   liaison remet alors aussitôt ρ à zéro (`:SXRr,0000000000000000#`) avant la relecture, pour ne pas
   laisser une pose à moitié faite que son propriétaire relu ne permettrait plus d'annuler
   [test `deg_s72_sxrd_refuse_sur_equatoriale`].
   **δ = 0 exactement est posé comme la signature**, la plus petite valeur canonique non nulle
   (§ 4.10) : une pose est toujours pendant une tenue, l'annulation ne l'est jamais.
3. **`:GXAS#`**, sur lequel l'opération est jugée (`judged_on`) :
   - l'octet 68 vaut fl(1 − fl(1 − ρ)), et l'octet 76 vaut le δ posé, au bit près (§§ 4.9, 4.10) ;
   - l'octet 0 bit 0 = 1 : sinon le suivi est arrêté et le décalage de vitesse est sans effet ;
   - l'octet 0 bits 2-3 = 3.

   La liaison rend ce qu'elle a relu ; ce que la boucle fait d'une relecture qui diffère est à la
   dégradation (S71 à S74) [test `deg_s71_relecture_differente_repose_une_fois`]
   [test `deg_s74_mode_relu`].
4. **Le bail** [arbitrage de l'architecte, 2026-10-17, E11-1]. Chaque `mount.set_rate_offset`
   exécuté renouvelle le bail du décalage de vitesse pour `‹bail décalage›` (5 s au départ,
   dégradation § 3.2). **À son expiration**, sans pose ni renouvellement de la boucle, la liaison
   annule elle-même (ci-dessous) et le dit : une boucle figée ou morte ne laisse pas un décalage de
   vitesse plus de `‹bail décalage›` (dégradation, S83) [test `deg_s83_bail_expire_annule`]
   [test `deg_s84_pointage_relance_ne_renouvelle_pas`]. La carte cible porte aussi son propre bail,
   `:SXRL,<ms>#`, qui défait le décalage même quand la liaison se tait (§ 3.4) : c'est une commande
   disponible, que la liaison n'emploie pas encore. C'est le motif du garde-fou de `move`
   (§ 13.1). Un renouvellement sans trame, qui éviterait de reposer une commande inchangée, n'est pas
   décidé : il attend la mesure de l'occupation du fil [carte 22].
   *Remplace, aux étapes 3 et 4, « ce que le pointage fait », « du pointage » et « un pointage figé
   ou mort » [décision 1 de l'architecte, 2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12,
   E7] ; les noms des tests ne changent pas.*

**Annuler** (`mount.cancel_rate_offset` ; l'expiration du bail ; l'ouverture, ci-dessous).
1. **Le propriétaire**, sur un `:GXAS#` de moins de `‹fraîcheur›` (lu s'il le faut) : un décalage de
   vitesse relu qui n'est pas celui de Cyclops n'est jamais annulé — ni nul (rien à annuler), ni
   celui d'un autre client (dégradation, S76) [test `deg_s76_decalage_d_un_autre_client`]. Rien ne
   part alors. L'ouverture, qui n'a pas cette étape, est la seule exception : R12 et R14
   (ci-dessous). Reste la fenêtre d'un échange
   entre cette lecture et la pose, comme R6 de la dégradation.
2. **`:SXRr,0000000000000000#`** puis **`:SXRd,0000000000000000#`**, la forme canonique de zéro.
3. **`:GXAS#`** : les octets 68 et 76 à 0, et l'octet 0 bits 2-3 revenu à 0, sidéral
   (`MountQueriesTracking.cpp:172-173`). Le bail prend fin.

**Le propriétaire du décalage de vitesse relu**, que la liaison publie après chaque `:GXAS#` :
**Cyclops** si les octets 68 et 76 valent, au bit près, ce que sa dernière pose a dû y laisser
(étape 3) ; **un autre client** s'ils valent autre chose de non nul ; **aucun** s'ils sont nuls.
**La marque est effacée** dès qu'une relecture ne montre plus de décalage de vitesse de Cyclops :
son annulation relue, zéro relu (un autre client l'a effacé, la carte a redémarré), ou celui d'un
autre client relu. Sinon une liaison relancée annulerait le décalage d'un autre. **Pendant une
annulation due** (« À l'ouverture », ci-dessous), tout décalage non nul relu est celui de Cyclops :
le propriétaire relu ne l'efface pas, seul zéro relu l'efface. La liaison n'annule
jamais le décalage de vitesse d'un autre client (« Annuler », étape 1), hors R12 et R14 à
l'ouverture et pendant l'annulation due qui la prolonge (ci-dessous)
(*Remplace « hors R12 et R14 à l'ouverture (ci-dessous) » et ajoute la phrase « Pendant une
annulation due… » [#395]*) ; elle ne refuse pas pour autant une pose par-dessus : c'est la boucle qui
n'en demande pas, sauf sur une action de l'utilisateur (dégradation, S76 ;
`7_Docs/contrat-socket-liaison.md` § 4.5).
*Remplace « c'est le pointage qui n'en demande pas » [décision 1 de l'architecte, 2026-10-23, #341 ;
`7_Docs/contrat-conduite.md` § 12, E7].*

**À l'ouverture** (D5, après l'étape 3), la liaison relit les octets 68 et 76 :
- **avec la marque** : un décalage de vitesse relu est tenu pour celui de Cyclops — il peut être la
  valeur indéterminée d'un résidu `:SXRr` ou `:SXRd` sans virgule (§ 2.6) — et il est annulé,
  toujours, même s'il vaut la dernière pose et que le bail court encore : une session perdue pendant
  une tenue est une suspension (`mount_mute`), et toute suspension annule, sauf le ciel perdu
  [arbitrage de l'architecte, 2026-10-17, E11-5]. La boucle, si elle vit, repose ensuite
  (dégradation, S80, S81, S85, S88) (*Remplace « Le pointage, s'il vit, repose »*). **Le décalage
  n'est pas gardé quand le bail court encore** [arbitrage de l'architecte, 2026-10-18] : une coupure
  plus courte que le bail fait perdre au plus une seconde environ de décalage, `‹borne›` × 1 s, soit
  15″ sur le ciel, invisible à 81× ; l'exception coûterait une règle d'ouverture de plus et un état
  gardé à travers la perte de session (dégradation, § 5.11, « Ce qui a été arbitré ») [test
  `deg_s80_residu_sxr_complet`] [test `deg_s81_residu_sans_virgule_annule_a_l_ouverture`] [test
  `deg_s85_liaison_relancee_annule_le_decalage_marque`] [test
  `deg_s88_session_perdue_decalage_marque_annule_a_la_reouverture`] ;
- **sans la marque, à la première ouverture d'un lancement de la liaison** (après un redémarrage du
  Pi, qui perd `/run`) : **un δ relu dont l'octet 0 vaut 0xff porte la signature**, il est tenu pour
  celui de Cyclops et annulé, en le disant [arbitrage de l'architecte, 2026-10-17, E11-3] ; un
  autre décalage non nul est celui d'un autre client : laissé, et dit (dégradation, S86)
  [test `deg_s86_pi_redemarre_decalage_signe_annule`]
  [test `deg_s86_pi_redemarre_decalage_d_un_autre_laisse`].

Les deux annulations de l'ouverture sont celles de l'étape « Annuler », sans son étape 1 : la marque
ou la signature y tiennent lieu de propriétaire.

**Une annulation de l'ouverture qui échoue reste due** [décision de l'architecte, #395] : un échange
raté — la session gardée ou non, la réponse de `:SXRr` invalide ou perdue après que la carte l'a
exécutée, qui laisse ρ à 0 et δ intact, ou `:SXRd` coupé — ou une relecture qui ne montre pas zéro
ne la fait pas disparaître. Le principe est celui du circuit fermé : une obligation de sécurité ne
s'éteint pas parce qu'une tentative a échoué ; c'est un appui de la boucle sous le seul bail de la
liaison, sur une carte d'origine, avec le chien de garde et `‹borne›`.
- **Sa cause** : la marque ou la signature qui l'a ouverte. Elle n'est pas rejugée par l'étape 1
  de « Annuler » à chaque tentative.
- **Sa cadence, sans plafond** : la liaison la retente — `:SXRr` et `:SXRd` à zéro, puis
  `:GXAS#` — au plus une fois par `‹période de reprise›` (1 s, dégradation § 3.2), mesurée depuis
  la fin de la tentative ratée, comme un tour de son propre travail, jamais une attente.
  `‹N échecs›` ne la borne pas : les `:GXAS#` du `poll` réussissent entre deux tentatives. Elle
  se dit une fois, quand elle naît, et dans l'état publié tant qu'elle court
  (`7_Docs/contrat-socket-liaison.md` § 4.5) [test
  `deg_s88_les_retentatives_ont_une_cadence_pas_de_plafond`].
- **Ses deux issues** : zéro relu (l'annulation, un autre client, la carte redémarrée), ou une pose
  de Cyclops, qui la remplace par un décalage sous bail neuf ; la liaison n'annule pas la pose
  qu'elle vient de faire [test `deg_s88_une_pose_met_fin_a_l_obligation`]. La boucle n'en envoie pas
  avant l'annulation relue (dégradation, S88).
- **Elle prolonge la règle de l'ouverture** : tant qu'elle court, tout décalage non nul relu est
  tenu pour celui de Cyclops, comme à l'ouverture sous la marque ou la signature. Une annulation à
  moitié faite (ρ à 0, δ intact), la valeur indéterminée d'un `:SXRd` coupé (§ 2.6), la valeur de
  l'ouverture relue par une liaison relancée ne ressemblent ni à la dernière pose ni à zéro : le
  propriétaire relu les dirait « un autre client », et δ est l'axe qui dérive jusqu'à 15″ par
  seconde sidérale [test `deg_s85_le_jugement_du_proprietaire_ne_defait_pas_l_obligation`].
- **La marque la porte** : la liaison écrit la marque quand l'obligation naît, si elle n'y est pas
  (le cas de la signature) ; tant qu'elle court, le jugement du propriétaire ne l'efface pas ; elle
  s'efface à zéro relu. Elle survit ainsi à la perte de session comme à une relance de la liaison
  (S85) : l'ouverture suivante annule de nouveau, sous la même cause [test
  `deg_s88_l_obligation_survit_a_la_perte_de_session_avec_la_marque`] [test
  `deg_s86_l_obligation_survit_a_la_perte_de_session_par_la_signature`] [test
  `deg_s85_l_obligation_survit_a_la_relance_de_la_liaison`]. Une marque qui ne s'écrit pas (un
  `/run` en erreur) n'arrête pas l'obligation, gardée en mémoire jusqu'à la fin du lancement, et
  l'échec se dit (`mark_error`). Les tests de l'échec au premier échange comme au second :
  [test `deg_s88_l_annulation_ratee_a_l_ouverture_est_retentee`] [test
  `deg_s86_l_annulation_ratee_par_la_signature_est_retentee`].

**Ce que la signature ne ferme pas** : un autre
client dont le δ non nul a, par hasard, son octet 0 à 0xff, une chance sur 256 pour une valeur
quelconque, voit son décalage annulé (dégradation, R12). La marque durable, qui le fermerait,
viendra avec la partition inscriptible du Pi. **Ce que la marque ne ferme pas** : avec elle, tout
décalage relu à l'ouverture est tenu pour celui de Cyclops, exprès (un résidu sans virgule ne se
distingue pas d'une valeur posée par un autre) ; un autre client qui pose le sien pendant que la
liaison est morte, ou pendant la session perdue, la carte vivante, le voit annulé à la réouverture
(dégradation, R14) [test `deg_r14_decalage_pose_pendant_la_coupure_annule`]. **L'annulation due
prolonge cette fenêtre** : un autre client qui pose son décalage pendant qu'elle court le voit
annulé à la tentative suivante, ce que R12 et R14 font à l'ouverture, prolongé sur la durée de
l'obligation [décision de l'architecte, #395]. Et elle ne couvre pas un redémarrage du Pi après un
`:SXRd` coupé : `/run` perdu, la marque l'est avec lui ; la signature la remplace à la première
ouverture si δ la porte encore, mais la valeur indéterminée d'un `:SXRd` coupé peut l'avoir perdue
— le trou que R12 attribue déjà à la marque non durable.

### 6.5 OPM : avant tout mouvement, puis la montée de 45°

OPM part d'un tube à l'horizontale, pointé vers n'importe quelle direction dégagée, souvent sur une
monture qui vient de démarrer : à la maison, suivi arrêté, cibles à 0/0. Ce tronc est commun aux
trois chemins des §§ 6.6 à 6.8.

1. **L'ouverture** (D5) a vérifié H1, H4 à H6, lu le type de monture (H3) et le lieu (`:Gtf#`,
   `:Ggf#`). La montée de 45° et son `:MA#` sont vérifiés en alt-az ; non vérifiés en équatoriale
   (H3, « Limite de vérification ») : rien ne les refuse sur un autre type.
2. **`:GXAS#`, avant tout mouvement.** Cyclops y lit :
   - **la date et l'heure** (octets 6 à 11) et **ce qu'en dit le GNSS** (octet 3 bits 0-4), qu'il
     publie avec le lieu (§ 5.3). Après le premier mouvement, les drapeaux GNSS tombent
     (H7) ;
   - **l'état de départ** : non parqué, aucun goto, aucun guidage, aucune spirale, erreur nulle ;
   - **le chemin** : l'octet 1 bit 3 dit s'il y a un modèle valide, l'octet 100 bits 0-4 si une
     séance par étoiles est ouverte. Ne s'y voient ni une séance `:AA#` (H8), ni une séance par
     étoiles close mais restée armée (§ 4.14). Un `:AB#` abandonnerait aussi bien la séance d'un
     autre client que celle de Cyclops : le fil ne dit pas à qui elle est.
3. **`:Sz<a>#` puis `:Sa<h + 45°>#`**, avec l'azimut a et la hauteur h relus à l'étape 2 (octets 28
   à 43), sous la forme canonique du § 4.11. Chacun doit répondre `1`.
4. **`:MA#`**, qui doit répondre `0` (§ 4.12). La montée vise la hauteur du modèle courant, celle que
   l'étape 2 a lue : elle monte de 45° sur l'axe de hauteur, à la rotation du modèle près. Elle ne
   touche pas la cible en AD/Dec d'un autre client, et ne démarre pas le suivi. Un `1` à la maison
   dit que H10 est fausse ; un `0` ne dit pas qu'elle est vraie (H10).
5. **Relire `:GXAS#`** jusqu'à ce que l'octet 0 bit 1 et l'octet 100 bits 5-7 soient à 0, dans une
   attente bornée. La hauteur et l'azimut relus valent le point visé à `‹tolérance montée›` près.
   Sinon, la cible en hauteur-azimut a été altérée ou remplacée (§ 4.11) : Cyclops refait les
   étapes 3 à 5 **vers le même point**, celui que l'étape 2 a fixé, ou abandonne, et rien n'a été
   posé. Il ne refait jamais l'étape 2 : la hauteur relue après un mouvement viserait 45° au-dessus
   d'un point déjà monté, peut-être d'une montée presque faite (reporté du § 9 de la dégradation,
   point 12).
6. **La résolution.** Le suivi est arrêté : le tube est immobile en hauteur-azimut, et la position
   résolue, datée par son image, se propage à l'instant de chaque écriture qui l'emploie (§ 6.2,
   étape 1).

À la fin du tronc, rien n'est posé dans la monture, hormis la cible en hauteur-azimut et « à la
maison » effacé. Ce qui l'interrompt proprement : rien à défaire.

### 6.6 OPM : construire le modèle

Décalage œil–tube connu, pas de modèle valide (octet 1 bit 3 = 0), aucune séance ouverte. Le tronc
du § 6.5 est fait ; P1 est la position du tube, la position résolue corrigée du décalage.

1. **`:GXAS#`** : aucun goto, aucun guidage, non parqué (la garde de `:A0` est à Cyclops, § 4.13).
2. **`:A0,r<n>#`**, 4 ≤ n ≤ 7, qui doit répondre `1`. Le modèle enregistré est effacé à cet
   instant (§ 4.13) : une construction qui échoue ensuite laisse la monture sans modèle. Cyclops
   pose la marque de sa séance sur le Pi avant d'émettre.
3. **`:GXAS#`** : phase « choix », étoile 1, octet 1 bit 3 = 0, cible 0/0, suivi actif ;
   **`:GXAn#`** = `0#`. La position rapportée est celle de la maison : elle ne sert à rien jusqu'à
   l'étoile 1.
4. **`:SrL` puis `:SdL`**, avec P1 à l'instant de l'étape 6 ; chacun répond `1`. Entre l'étape 2 et
   l'étape 6, la monture suit le ciel avec les vitesses de la maison (§ 4.13) : ces trois échanges se
   font sans attente.
5. **`:GXAS#`** : la cible relue vaut P1 (§ 6.2, étape 3, pour une cible qui ne la vaut pas).
6. **`:A1#`**, qui répond `1`. **Relire** : `:GXAn#` = `1#` ; octet 100 = phase « choix », étoile
   2 ; la position vaut P1 à `‹tolérance sync›` près.
7. **Pour k = 2 à n** :
   - un goto vers le point k de la répartition, en hauteur-azimut (`:Sz`, `:Sa`, `:MA#`, §§ 4.11,
     4.12) ou en AD/Dec (`:SrL`, `:SdL`, `:MS#`, § 4.8), jamais pendant un goto, et l'arrivée relue
     (§ 6.5, étape 5) ;
   - la résolution, et P_k, la position du tube ;
   - `:SrL` puis `:SdL` avec P_k, et `:GXAS#` qui relit la cible P_k ;
   - **`:A<k>#`**, qui répond `1` ; pour k = n, la réponse vient après l'ajustement [carte 13] ;
   - **relire** : `:GXAn#` = k ; octet 100 = phase « choix », étoile k + 1, pour k < n.
8. **L'acceptation** (§ 4.17) : octet 100 bits 0-4 = 0 et octet 1 bit 3 = 1 ; `:GXAn#` = n ;
   `:GXAr#` fini, au plus `‹RMS max›` ; `:GXAf#` = `-PI#`.
9. **Accepté : `:AW#`**, qui répond `1`, puis Cyclops efface sa marque. L'enregistrement ne se relit
   pas sur le fil (§ 4.16). **Refusé : `:AB#`**, qui répond `1`, puis `:GXAS#` relit octet 100 bits
   0-4 = 0 et octet 1 bit 3 = 0, et Cyclops efface sa marque : la monture est sans modèle, et le dit.

**Ce qui l'interrompt proprement**, de l'étape 2 à l'étape 8 : `:AB#`, relu comme à l'étape 9, puis
l'effacement de la marque. Cela vaut pour un échec de résolution, un abandon par l'utilisateur, une
réponse qui manque, un goto ou un guidage d'un autre client relu en cours de séance, une étoile ou
une phase relues qui ne sont pas celles attendues (une étoile étrangère, § 4.14), une hypothèse qui
tombe (§ 6.1). **Ce qui ne s'émet jamais** : un `:A<k>#` renvoyé avant que `:GXAn#` ait dit si le
premier est entré (§ 4.14) ; un `:A<k>#` ou un `:AW#` après la clôture ou l'abandon (la séance reste
armée, § 4.14) ; un `:AW#` sur le seul octet 1 bit 3 (§ 4.16).

### 6.7 OPM : la première mise en service

Pas de décalage œil–tube. Cyclops doit le mesurer sur une étoile que l'utilisateur centre à
l'oculaire, et la monture doit tenir l'étoile pendant ce temps. C'est la seule séance qui s'ouvre sans
décalage, et elle ne se ferme jamais : elle n'enregistre qu'une étoile non corrigée, puis s'abandonne.

1. Le tronc du § 6.5 est fait. Un goto amène l'étoile choisie au centre de la caméra (`:Sz`, `:Sa`,
   `:MA#`, ou `:SrL`, `:SdL`, `:MS#`) : un mouvement, qui ne pose aucune vérité. La résolution la
   confirme.
2. **La séance provisoire** : `:A0,r<n>#`, 4 ≤ n ≤ 7, puis `:SrL`, `:SdL` avec la position de
   l'étoile **non corrigée**, relue, puis `:A1#`, comme au § 6.6, étapes 1 à 6. Rien d'autre : avec
   une étoile sur n ≥ 4, la séance ne peut pas se clore (§ 4.14). Le modèle enregistré est effacé à
   l'ouverture : c'est le prix de la première mise en service.
3. Le suivi a démarré à l'ouverture, et la première étoile a synchronisé la monture sur l'étoile :
   le modèle synthétique la tient dans l'oculaire pendant que l'utilisateur la centre. Les gestes
   de l'utilisateur passent par la raquette (le relais) ou par le joystick de l'écran de Cyclops
   (la voie de l'utilisateur, action `move`, § 13.1), hors du jeu fermé du pointage : ce sont les
   mêmes trames. Pendant qu'ils bougent la monture, l'octet 3 bits 5-7 montre le guidage « boutons »
   (`Command_M.cpp:160-180` ; `MountMove.cpp:69`) : le pointage n'émet alors aucune commande
   d'alignement.
4. L'utilisateur valide ; la résolution qui suit donne le décalage œil–tube.
5. **`:AB#`**, qui répond `1`, relu : octet 100 bits 0-4 = 0, octet 1 bit 3 = 0, `:GXAn#` = `0#`. Le
   suivi continue, les axes ne bougent pas. Puis la construction du § 6.6, depuis son étape 1 :
   l'étoile centrée est sa première étoile.

**Ce qui l'interrompt proprement** : `:AB#`, à toute étape après l'ouverture, comme au § 6.6. Une
coupure de Cyclops pendant la séance provisoire se reconnaît à sa marque au redémarrage.

### 6.8 OPM : recaler un modèle existant

Décalage connu, modèle valide (octet 1 bit 3 = 1), aucune séance ouverte. C'est le cas de toutes les
sorties qui suivent la première.

1. Le tronc du § 6.5 est fait ; P est la position du tube.
2. **Le sync qui préserve la cible d'un autre client, § 6.2**, avec P. Le suivi peut être arrêté :
   c'est le cas au démarrage, et le sync le démarre, ouvre la grâce de 10 s et met fin à la lecture
   du GNSS (§ 4.7).
3. **Ce qui se relit en plus**, à l'étape 5 du § 6.2 : l'octet 1 bit 3 vaut toujours 1, l'octet 99
   et l'octet 100 bits 0-4 toujours 0 : le modèle est intact. Un modèle ou des références qui
   changent disent que le sync a été absorbé par une séance (§ 6.2, étape 5) [test
   `cm_on_a_stopped_mount_starts_tracking_and_leaves_home`].
4. **Rien n'est enregistré** : un recalage ne change pas le modèle, et il n'y a pas d'`:AW#`.

**Ce qui l'interrompt proprement** : le chemin d'abandon du § 6.2, qui restaure la cible d'un autre
client si Cyclops l'a remplacée. Aucune commande d'alignement n'est émise : ni `:A0`, ni `:AB#`, qui
effaceraient le modèle enregistré.

## 7. Ce qu'un autre client peut faire, et ce que Cyclops en voit

Vu de la carte, Cyclops est un client comme un autre : il n'y a qu'un état, partagé par tous
(`Command.h:48-59` ; `Command.cpp:93-113`, où aucune commande ne dépend du canal sauf `:SB`). Le
dernier qui écrit gagne. Cyclops ne peut pas l'empêcher ; il peut le **voir** en relisant.

| Ce que fait un autre client | Trames | Effet sur ce que Cyclops a posé | Ce que Cyclops en voit dans `:GXAS#` |
|---|---|---|---|
| poser une cible | `:Sr`, `:Sd`, `:SrL`, `:SdL` ; `:CU#`, `:MU#` | remplace la cible ; dans une séance de Cyclops, entre sa pose et son `:A<k>#`, fait enregistrer la cible de l'autre comme étoile (§ 4.14) | octets 52-67 |
| poser une cible en hauteur-azimut | `:Sz`, `:Sa`, dans n'importe quelle précision | le `:MA#` de Cyclops va au point de l'autre (§ 4.11) | invisible : seule l'arrivée du goto le montre (octets 28-43) |
| synchroniser | `:CM#`, `:CS#`, `:CA#`, `:CU#` | la position saute ; le suivi démarre, sauf pour `:CA#` et `:CU#` (`Command_C.cpp:57, 60-78`) | la position (12-43) saute sans goto |
| lancer un goto | `:MS#`, `:MA#`, `:MU#`, `:MF#` | le décalage de vitesse de Cyclops continue de s'appliquer | octet 0 bit 1 ; octet 100 bits 5-7 |
| arrêter | `:Q#` | interrompt un goto en cours ou un mouvement, pas le suivi (`Command_Q.cpp:9-19`) | l'état de goto tombe avant l'arrivée |
| arrêter le suivi | `:Td#`, `:ST0#` | le décalage de vitesse n'a plus d'effet | octet 0 bit 0 |
| changer la vitesse de suivi | `:TQ#`, `:TS#`, `:TL#`, `:TT#`, `:TR#`, `:T+#`, `:T-#`, `:ST…#`, `:SXRh`, `:SXRr`, `:SXRd` | efface ou remplace le décalage de vitesse | octets 68-83 ; octet 0 bits 2-3 |
| guider ou bouger un axe | `:Mg…#`, `:Me#`, `:Mw#`, `:Mn#`, `:Ms#`, `:M1…#`, `:M2…#`, ST4 | le `:CM#` de Cyclops est refusé sans réponse ; son `:MS#` répond `7` | octet 3 bits 5-7 |
| parquer, aller à la maison | famille `:h…#` | refuse le sync et le goto | octet 0 bits 4-6 |
| aligner | `:AA#`, `:AC#`, `:AB#`, `:A…#` | `:AA#`/`:AC#` remettent le modèle à zéro, EEPROM comprise, et synchronisent sur la maison (`Command_A.cpp:334-344`) ; une séance `:AA#` absorbe les deux syncs suivants ; `:A0…#`, `:A*…#` et `:AB#` effacent le modèle, EEPROM comprise (§§ 4.13, 4.15) ; dans une séance de Cyclops, `:A<k>#` ajoute une étoile étrangère, `:AB#` l'abandonne, `:A0…#` la remplace (§ 4.13) ; après une clôture, `:A<k>#` change le modèle validé (§ 4.14) | octet 1 bit 3, octet 99, octet 100 bits 0-4, `:GXAn#`, la position ; une séance `:AA#` est invisible (H8), une séance par étoiles close et restée armée aussi (§ 4.14) |
| enregistrer le modèle | `:AW#` ; `:hQ#`, qui enregistre aussi le modèle (`MountParkHomeController.cpp:31-50`) | enregistre l'état de la RAM : pendant une séance de Cyclops, un modèle inachevé (§ 4.16) | invisible : l'EEPROM ne se lit pas sur le fil |
| demander un côté de pilier | `:SmE#`, `:SmW#` | consommée par le prochain `:CM#`, celui de Cyclops compris | invisible avant ; octet 0 bit 7 après |
| changer de site | `:W0#`, `:W1#`, `:W2#`, `:gs#` ; `:St`, `:Sg` à la maison ou parqué | `:W`/`:gs#` et `:St` remettent le modèle à zéro, EEPROM comprise, et synchronisent sur la maison (`Command_W.cpp:11-25` ; `Command_GNSS.cpp:175-195` ; `Command_S.cpp:261-291`) | octet 0 bit 6, octet 1 bit 3, la position ; le lieu par `:Gtf#`, `:Ggf#` |
| changer l'heure | `:SL…#`, `:SC…#` (`Command_S.cpp:62-74, 160-172`) ; `:SXT0`, `:SXT1`, `:SXT2` (`Command_SX.cpp:483-524`) | le TSL saute ; l'AD relue saute | octets 6-11 et 44-51 |
| changer la réfraction | `:SXrg,…#`, `:SXrt,…#` | casse H5 | invisible : relire `:GXrg#`, `:GXrt#` |
| changer les codeurs | `:SXE…#`, `:EM…#` | peut casser H6 | octet 5 bits 0 et 2 ; `:GXEO#` |
| faire redémarrer la carte | `:$!#`, `:S!n#`, certains `:SX…#` (`Command.cpp:123-124` ; `Command_S.cpp:26` ; `Command_SX.cpp:131, 541, 789` ; `Command_dollar.cpp:19`) | la ligne se tait ; au retour, la monture est à la maison ou parquée, suivi arrêté, décalages nuls, mode sidéral, cibles à 0/0 (`Application.cpp:115-122` ; `Mount.cpp:58-72`), sans séance `:AA#` ni par étoiles, sans demande de côté (`Mount.cpp:50-80` ; `EEPROM.cpp:294`). Le modèle revient valide de l'EEPROM s'il y avait été enregistré (`EEPROM.cpp:305-327`), sans son nombre d'étoiles, son RMS ni ses termes résolus (§ 4.17) [test `point_05_a_restart_silences_the_line_then_returns_the_reboot_state`] | plus de réponse, puis le nouvel état |
| basculer la précision | `:U#` | aucun : aucune trame de Cyclops n'en dépend (`Command_S.cpp:91-100, 240-249` ; `Command_G.cpp:150, 247` ; `:GXAS#` est binaire ; `:Sz`, `:Sa` sous leur forme canonique, § 4.11) | — |
| changer le débit | `:SBn#` sur l'USB | ne touche que l'USB (`Command_S.cpp:46-51`) | — |

**Sans aucun client, la sécurité de la carte** agit aussi sur l'état partagé (reporté du § 9 de la
dégradation, point 11) : une monture à la maison ou parquée qui porte une erreur est resynchronisée
sur la maison, la maison ou le parc enregistrés effacés de l'EEPROM (H10, « La règle générale »).
Cyclops en voit l'octet 0 bits 4 à 6, la cible à 0/0, le suivi arrêté ; l'octet 4 rarement, l'erreur
étant effacée dans le même appel (`MountParkHomeController.cpp:290`) [I].

**Ce que la liaison voit de plus.** Depuis que la raquette portée passe par le relais de la liaison
(§ 0), ses trames ne sont plus celles d'un « autre client » invisible : la liaison voit chacune, sa
réponse, et l'ordre où elle passe entre ses propres séquences. Ce qu'elle en lit, et ce que le démon
en fait, est au § 13.2. Le tableau ci-dessus reste vrai pour un client branché sur l'USB de la carte,
le seul que la liaison ne voit qu'à ses effets.

## 8. Les commandes que Cyclops ne doit pas émettre

Comme le § 3, cette liste lie le pointage de la liaison du démon. La voie de l'utilisateur n'émet que
sa table (§ 13.1), qui en reprend certaines, sous ses gardes ; le relais passe les trames de la
raquette, et n'en arrête que trois (§ 0) : le plafond de 27 octets, `:SBn#` et `:U#` valent pour
toutes les sources. *Remplace « Pour le driver INDI, la table de son plan remplace cette liste, à ceci
près que ses gardes sur l'état de la monture (fin du § 8) et le plafond de 27 octets lui restent
opposables (§ 0, « Le driver INDI »). » : le driver est sorti du dépôt [#364].*

L'ensemble fermé du § 3 fait foi : tout ce qui n'y est pas est exclu. Cette liste nomme les
exclusions qui ont une raison précise, pour qu'un ajout futur ne les réintroduise pas sans la lire.

| Trame | Raison | Source |
|---|---|---|
| `:SBn#` | change le débit de `Serial1` : la liaison est perdue jusqu'au redémarrage de la carte | `Command_S.cpp:39-60` |
| `:U#` | bascule la précision des formats pour tous les clients : un PC sur l'USB lirait autrement | `Command_U.cpp:9-14` ; `Command.h:58` |
| `:GR#`, `:GD#`, `:GA#`, `:GZ#`, `:Sr…#`, `:Sd…#` sans `L` | leur format dépend de la précision globale, qu'un autre client peut basculer | `Command_G.cpp:9-28, 39-117` ; `Command_S.cpp:101-104, 250-257` |
| `:Sa…#`, `:Sz…#` hors de la forme canonique du § 4.11 | sans secondes, ou avec des secondes non nulles, leur lecture dépend de la précision globale : la forme courte est refusée en haute précision, les secondes sont ignorées en basse. Seule la forme à secondes nulles est retenue (§ 4.11) | `Command_S.cpp:31-38, 334-341` ; `libraries/TeenAstroCommandDef/src/CommandCodec.cpp:145-163, 190-199` |
| `:CS#` | le même sync que `:CM#`, mais sans aucune réponse : l'acceptation ne se voit pas | `Command_C.cpp:22-58` (la réponse n'est écrite que pour `M`, 53-56) |
| `:CA#` | sync en azimut-hauteur sur la cible en hauteur-azimut, que rien ne relit (§ 4.11), à la minute d'arc ; il ne démarre pas le suivi | `Command_C.cpp:71-78` |
| `:Q#`, `:Qe#`… | arrête aussi les gotos et les mouvements des autres clients | `Command_Q.cpp:7-34` |
| `:Mg…#` | prend un état de guidage qui bloque les gotos et les syncs des autres ; sans moteurs actifs, son décompte ne se fait jamais | `Command_M.cpp:90-157` ; `MountGotoSync.cpp:406-407` ; `Application.cpp:184-192` |
| `:M1…#`, `:M2…#`, `:Me#`, `:Mw#`, `:Mn#`, `:Ms#` | l'axe garde sa vitesse sans fin si Cyclops se tait : ces états avancent la consigne sans aucune durée, à chaque tic de l'interruption sidérale en 1.6.12, même la boucle retenue (H1) ; `:M1`/`:M2` suspendent le suivi de l'axe | `Timer.cpp:287-306` ; `MountGuiding.cpp:109-139` ; `MountQueriesTracking.cpp:349-355` |
| `:MU#`, `:MF#` | gotos hors du besoin ; `:MU#` lit la cible en EEPROM et remplace la cible courante | `Command_M.cpp:78-89, 225-242` |
| `:T…#` | effacent le décalage de vitesse et le mode de suivi d'un autre client ; `:T+#`, `:T-#`, `:TR#` écrivent l'EEPROM ; `:Td#` arrête le suivi | `Command_T.cpp:14-85` |
| `:ST…#` | remplace la vitesse en angle horaire ; `:ST0#` arrête le suivi | `Command_S.cpp:295-319` |
| `:A*…#`, dont `:A*,r<n>#` | **une séance `:A*,r<n>#` ne se ferme jamais** : `:A*` pose sa première étoile comme amorce du modèle à deux étoiles, jamais comme étoile de l'ajustement ; à la troisième étoile, une amorce de trop remet le modèle à « pas prêt », et la clôture, qui l'exige, n'arrive jamais : la carte demande une étoile de plus, sans fin [test `a_star_session_opened_at_target_never_closes`]. Elle efface aussi le modèle, EEPROM comprise | `Command_A.cpp:179-227, 263-309` ; `libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:97-123` |
| `:AA#`, `:AC#` | remettent le modèle à zéro, EEPROM comprise, et synchronisent sur la maison ; `:AA#` ouvre une séance invisible, qui absorbe les deux syncs suivants de n'importe quel client (H8) et ne rend pas de RMS | `Command_A.cpp:334-344` ; `Command_C.cpp:26-44` |
| `:A0#`, `:A0,2#`, `:A0,m#`, `:A0,r3#`, `:A0,r8#`, `:A0,r9#` | les autres séances : à deux étoiles, sans ajustement à six paramètres ni RMS ; à pôle mécanique, pour une monture équatoriale ; n = 3, close par l'ajustement progressif ; n = 8 ou 9, un numéro d'étoile relu ambigu (§ 4.13) | `Command_A.cpp:57-78, 133-178` ; `Command_GX.cpp:246` |
| `:A<k>#` hors d'une séance que Cyclops vient d'ouvrir dans la même procédure, ou après sa clôture | accepté sans garde : il synchronise la monture, ouvre une séance ou change un modèle validé (§ 4.14) | `Command_A.cpp:228-313` |
| `:AB#` hors de la séance de Cyclops | abandonne la séance d'un autre client, et efface le modèle enregistré (§ 4.15) | `Command_A.cpp:345-356` |
| `:AW#` avant l'acceptation du § 4.17 | enregistre la RAM telle quelle : un modèle inachevé, ou l'effacement du modèle (§ 4.16) | `EEPROM.cpp:395-424` |
| `:AP#` | clôt une passe de pôle mécanique, et efface le modèle, EEPROM comprise | `Command_A.cpp:31-55, 314-326` |
| `:SXRe`, `:SXRf`, `:SXRX`, `:SXR0`…`:SXR3`, et les autres `:SX…#` de réglage | écrivent l'EEPROM ou changent un réglage | `Command_SX.cpp:235-278, 324-341` |
| `:SXME`, `:S!n#`, `:$!#`, `:$$#`, `:$X#` | redémarrent la carte, effacent toute l'EEPROM ou réinitialisent les drivers | `Command_SX.cpp:531-547` ; `Command_S.cpp:18-30` ; `Command_dollar.cpp:9-32` |
| `:SU#`, `:Sh…#`, `:So…#`, `:SM…#`, `:SN…#`, `:SO…#`, `:Sn…#`, `:Se…#` | écrivent l'EEPROM | `Command_S.cpp:320-330, 143-159, 218-232, 173-188, 212-217, 75-83` ; `Site.hpp:77-101` |
| `:St…#`, `:Sg…#`, `:SG…#`, `:SL…#`, `:SC…#`, `:SXT…#`, `:W…#` | réécrivent l'heure ou le lieu, dont TeenAstro est la référence (H7) ; `:W` et `:St` effacent le modèle, `:W` resynchronise sur la maison | § 7 |
| `:gs#` | réécrit le lieu et l'heure depuis le GNSS et enregistre le lieu, resynchronise sur la maison et **efface le modèle, EEPROM comprise**. Le drapeau qui semblerait le demander, l'octet 3 bit 3, tombe sans que la base ait bougé (H7) : un `:gs#` sur ce drapeau effacerait le modèle à chaque sortie | `Command_GNSS.cpp:135-163, 168-196` ; `Site.hpp:62, 74, 84` |
| `:GM#`, `:GN#`, `:GO#` | **des lectures qui écrivent l'EEPROM** quand le nom du site est vide | `Command_G.cpp:167-182` |
| `:GXDW#`, `:GXDW2#`, `:GXDW4#` | des lectures qui remettent des compteurs à zéro | `Command_GX.cpp:512-541` |
| `:E…#` | push-to à codeurs, hors sujet ; certains forcent le recalage permanent | `Command_E.cpp` ; `MountQueriesTracking.cpp:404` |
| `:Sm…#` | Cyclops n'a pas de côté de pilier à demander, et la demande survit jusqu'au prochain sync de n'importe quel client | `Command_S.cpp:189-211` ; `Command_C.cpp:14-19` |
| l'octet 0x06 seul | forme une commande à lui seul (§ 2.1) | `CommandSerial.cpp:34-39` |
| toute trame de plus de 27 octets | écrit hors du tampon de trame | `CommandSerial.cpp:42-46` |

Et, dans le jeu fermé lui-même :
- **jamais `:MS#` ni `:MA#` tant que l'état relu montre un goto**, attente d'arrivée comprise
  (§§ 4.8, 4.12) ;
- **jamais le `:MS#` du goto de centrage tant que l'état relu montre une spirale** : à son premier
  tour, elle le laisse passer et reprend à l'arrivée (§§ 4.8, 6.3) ;
- **jamais `:A0,r<n>#` ni `:A<k>#` tant que l'état relu montre un goto, un guidage ou un parc** :
  la carte les accepte sans garde (§§ 4.13, 4.14) ;
- **jamais `:A0,r<n>#` ni `:AB#` pour recaler** : ils effacent le modèle enregistré (§ 6.8).

## 9. Constats sur le firmware

Ces constats tiennent à la lecture du code. Ils ne proposent aucune modification. **Aucune
nécessité firmware n'est démontrée** : tout ce que demande ce contrat existe dans 1.6.11 et 1.6.12,
et répond sur le fil.

1. **Aucune séquence de trames n'est atomique**, même envoyée d'un bloc (§ 2.5, D2).
2. **Les analyseurs ne contrôlent pas la fin de la trame** : `:CMxyz#` est un sync (§ 2.1).
3. **`:SrL` et `:SdL` acceptent une valeur vide ou non numérique, lue comme 0**
   (`Command_S.cpp:93-95, 242-244`). `conv_end` est calculé, mais jamais testé.
4. **`:SXRr` et `:SXRd` n'ont ni borne ni test de finitude.** Leur lecture de repli prend le préfixe
   décimal de n'importe quel texte (`Command_SX.cpp:279-323`).
5. **`:SXRr` remplace toute la vitesse en angle horaire**, et passe le mode à « cible » : une vitesse
   solaire ou lunaire d'un autre client est perdue (§ 4.9).
6. **`:SXRr` et `:SXRd` sans virgule lisent au-delà de la fin de la trame**, dans le reste de la
   commande précédente (§ 2.6).
7. **`:CM#` consomme le côté de pilier demandé par un autre client** (`Command_C.cpp:14-19`).
8. **Une séance `:AA#` ouverte est invisible**, et elle transforme les deux syncs suivants, de
   n'importe quel client, en étoiles d'alignement (`Command_C.cpp:26-44` ; `Command_A.cpp:334-344`).
9. **Lire `:GXAS#` modifie la phase d'alignement rapportée** (§ 5.1), sans effet sur la commande.
10. **`:GM#`, `:GN#` et `:GO#` sont des lectures qui écrivent l'EEPROM** quand le nom est vide
    (`Command_G.cpp:173-179`).
11. **Le bourrage des réponses est du code mort** : les réponses partent à leur longueur naturelle
    (§ 2.3).
12. **Un goto demandé pendant un goto**, accepté ou refusé, remet l'état à « aucun goto ». Il laisse
    le premier goto sans pilote [I] [carte 9] et, pour le code `5`, une demande d'arrêt en attente
    qui arrête le goto suivant dès son départ (§ 4.8) [test
    `a_goto_after_a_goto_refused_with_5_stops_at_once`].
13. **Les erreurs « défaut moteur » et « capteur de limite » ne sont jamais levées.** Le drapeau de
    défaut d'un axe n'est jamais écrit (`Axis.hpp:12`), et aucun `setError` ne pose la seconde
    (§ 4.8). Un moteur débranché ne se voit donc pas sur le fil.
14. **Une séance `:A*,r<n>#` ne se ferme jamais** (§ 8). La séance qui se ferme est celle de
    `:A0,r<n>#` (§ 4.13).
15. **La séance par étoiles reste armée après sa clôture** : un `:A<k>#` égaré change le modèle
    validé (§ 4.14).
16. **`:A<k>#` est accepté hors séance, sauf `:A3#`, et k n'est comparé à rien** : un `:A<k>#`
    égaré synchronise la monture ou ajoute une étoile (§ 4.14).
17. **Aucune commande d'alignement n'a de garde** : `:A0,r<n>#`, `:A<k>#`, `:AB#` et `:AW#` sont
    acceptés en goto, en guidage, parqué ; en goto, `:A0` répond `1` sans sa synchronisation sur la
    maison (§§ 4.13 à 4.16).
18. **L'octet 1 bit 3 vaut 1 dans une séance ouverte, dès la deuxième étoile** : seul, il ne dit pas
    qu'un modèle est fini (§ 4.14).
19. **`:AW#` enregistre la RAM telle qu'elle est**, modèle non valide compris, qu'il efface ; et
    rien ne relit l'enregistrement sur le fil (§ 4.16).
20. **Un échec de l'ajustement final est masqué** : le modèle à deux étoiles est déclaré valide, et
    `:GXAr#` et `:GXAf#` gardent les valeurs de l'ajustement précédent (§ 4.17).
21. **Le nombre d'étoiles, le RMS et les termes résolus ne sont pas enregistrés** : après un
    redémarrage, seul l'octet 1 bit 3 dit qu'il y a un modèle (§ 4.16).
22. **`:A0` remet les deux cibles à 0/0 et fait croire la monture à la maison** jusqu'à la première
    étoile (§ 4.13).
23. **`:Sz` et `:Sa` ignorent les secondes en basse précision**, mais acceptent la forme qui les
    porte (§ 4.11).
24. **`:MA#` ne démarre pas le suivi, `:MS#` si** (§ 4.12).
25. **La sécurité efface la maison ou le parc enregistrés** quand une monture à la maison ou parquée
    porte une erreur, puis la resynchronise sur la maison (H10, « La règle générale ») [tests
    `h10_the_safety_erases_a_saved_home_that_carries_an_error`,
    `h10_the_safety_erases_a_saved_park_that_carries_an_error`].
26. **`:SU#` enregistre l'AD de la position utilisateur en heures, et `:MU#` et `:CU#` la relisent en
    degrés.** `:SU#` écrit `Ra(…) × RAD_TO_HOUR` (`Command_S.cpp:320-329` ;
    `libraries/TeenAstroMath/src/TeenAstroMath.h:43`) ; `:MU#` et `:CU#` posent cette valeur comme AD
    de la cible (`Command_M.cpp:229-232` ; `Command_C.cpp:63-65`), qui est en degrés partout ailleurs
    (`Command_S.cpp:242-247` ; § 4.5) ; l'EEPROM la dit « en degrés » (`EEPROM_address.h:37`).
    Un goto `:MU#` vise donc une AD quinze fois plus petite que la position enregistrée, et un sync
    `:CU#` y synchronise la monture [test
    `su_saves_the_right_ascension_in_hours_and_cu_mu_read_it_in_degrees`].
27. **Un `:Q#` pendant l'attente d'arrivée d'un goto laisse un arrêt en attente.** Pendant l'attente,
    `moveTo()` rend la main avant de traiter la demande d'arrêt (`MountMoveTo.cpp:36-48`), et ne
    tourne plus une fois l'état de goto revenu à « aucun » (`MountQueriesTracking.cpp:358-359`) ; la
    demande posée par `:Q#` (`Command_Q.cpp:12-13` ; `MountQueriesTracking.cpp:101`) reste donc vraie,
    et le goto suivant la traite à son premier tour (`MountMoveTo.cpp:98-122`). Il s'arrête alors
    aussitôt, comme après un refus `5` (§ 4.8), le même mécanisme ; un sync entre les deux ne
    l'efface pas [test `a_q_during_the_arrival_wait_leaves_a_stop_that_stops_the_next_goto`].
28. **`:MF#` ne répond rien sur une monture alt-az** : le retournement n'est fait que pour une monture
    allemande (`Command_M.cpp:78-89`). La raquette l'offre dans son menu Goto
    (`TeenAstroSHC/Actions_SyncGoto.cpp:47, 75-77`) et attend une réponse
    (`libraries/TeenAstroLX200io/src/LX200Client.cpp:762-775`) qui ne vient pas [test
    `mf_answers_nothing_on_an_altaz_mount`].
29. **Le commentaire de `:GXCS#` donne le jeu en pas et sa vitesse en pas par seconde**
    (`Command_GX.cpp:883-884`). Le code y range `backlashAmount`, en secondes d'arc d'axe, et
    `backlashRate`, en × sidéral (`Command_GX.cpp:946-960` ; `Axis.hpp:212-221`), les valeurs de
    `:GXMB` et `:GXMb` [test
    `gxcs_carries_the_backlash_in_arc_seconds_and_its_rate_in_times_sidereal_not_in_steps`]. Le même
    commentaire borne l'exposant des micropas de 0 à 8 (`Command_GX.cpp:887`) ; la carte le borne de
    1 à 8 (`EEPROM.cpp:599, 647`). Le § 3.1 écrit les unités du code.
30. **Une impulsion de guidage qui inverse un axe ne traverse pas son jeu.** L'interruption de pas
    appelle `move(!isGuidingStar())` (`Timer.cpp:342, 382` ; `MountGuiding.cpp:13`) : pendant une
    impulsion (`:Mg…#`) ou un guidage ST4, la compensation est coupée, et un pas dans l'autre sens
    porte la position dans le jeu à l'autre bout, d'un coup (`Axis.hpp:181-211`). `pos +
    backlash_movedSteps` perd alors le jeu entier sans que l'arbre tourne, et le suivi qui reprend
    dans l'ancien sens le traverse de nouveau. `:SXMB` remet aussi la position dans le jeu à 0 sans un
    pas (`Axis.hpp:212-217`) [test
    `a_backlash_write_or_a_reversing_guide_pulse_moves_the_backlash_position_without_a_step`]. Ni
    l'une ni l'autre n'est dans le jeu fermé (§ 8) : l'angle moteur de Cyclops les voit comme des
    réécritures d'un autre client (§ 3.2).
31. **`:GVb#` à 4 ne distingue pas un TMC2160 d'un TMC2660.** La carte 240 commente la valeur 4 comme
    « TMC2160 » (`Pins.TeenAstro.h:99`), la 260 comme « TMC2660 » (`Pins.TeenAstro.h:194`). Le firmware
    initialise ses drivers par la valeur de l'énumération (`EEPROM.cpp:450-451`), où 4 est `TMC2660`
    (`libraries/TeenAstroStepper/TeenAstroStepper.h:8-11`) : une carte 240 compilée pour un TMC2160
    les pilote par le code du TMC2660. `:GVB#` dit laquelle des deux cartes répond (§ 3.1). Ce que
    la mise en service en fait est à son opération.

## 10. À vérifier sur carte

Rien de cette liste n'est un fait. Chaque point dit l'essai qui le tranchera. Sauf mention, l'essai
se joue avec un PC sur l'USB qui envoie les trames de perturbation, et une capture de l'UART de
Cyclops.

1. **Délais de réponse de chaque commande du jeu fermé**, pour fixer `‹délai(commande)›` et
   `‹silence›`.
   - *Essai* : horodater l'envoi et la réception de chaque trame, sur au moins 1 000 échanges.
     D'abord sans autre client, puis avec un PC qui interroge `:GXAS#` en boucle, puis avec un
     focuser branché, puis pendant une commande focuser envoyée sur l'USB.
2. **Tampon de réception de `Serial1`.** Une trame de 23 octets envoyée pendant un blocage de boucle
   de 500 ms (commande focuser sur l'USB) arrive-t-elle intacte ?
   - *Essai* : `:SXRr,<valeur>#` envoyé au milieu du blocage, puis relu dans `:GXAS#`.
3. **Blocage de boucle pendant l'émission de `:GXAS#`.**
   - *Essai* : Cyclops interroge `:GXAS#` à sa cadence nominale. Le PC lit le pire temps de boucle
     par `:GXDW#` (sur l'USB, pas depuis Cyclops), avant et pendant.
4. **Format série.** Que le 8N1 soit bien celui de `Serial1`.
   - *Essai* : `:GVP#` répond `TeenAstro#` sans erreur de trame.
5. **La ligne pendant un redémarrage de la carte.** Cyclops reçoit-il des octets entre la fermeture
   et la réouverture de `Serial1` ?
   - *Essai* : capturer la ligne pendant un `:$!#` envoyé depuis l'USB.
6. **Durée du démarrage**, jusqu'à la première réponse sur `Serial1`.
   - *Essai* : mise sous tension, puis `:GVP#` toutes les 100 ms jusqu'à la réponse.
7. **Le résidu de trame.** Un début de trame laissé dans le tampon est-il bien exécuté par un `#`
   seul ? Un `#` seul sur un tampon vide reste-t-il bien sans réponse ?
   - *Essai* : envoyer `:SrL12` sans `#`, puis `#`, puis relire la cible dans `:GXAS#` ; puis
     envoyer `#` seul et vérifier le silence.
8. **Trame de plus de 27 octets.** L'octet écrit hors du tableau tombe-t-il sur l'index du tampon ?
   [I] Les déclarations se suivent (`Command.h:38-40`).
   - *Essai* : envoyer une trame de 28, puis de 30 octets, suivie de `:GVP#`, et observer les
     réponses. Cyclops n'en envoie jamais. Le point compte pour juger un flux corrompu.
9. **Goto pendant un goto.** Pendant un `:MS#` long lancé depuis l'USB, envoyer un second `:MS#`.
   Le premier axe continue-t-il vers sa cible à la vitesse de suivi ? Le goto suivant s'arrête dès
   son départ sur la fausse monture [test `a_goto_after_a_goto_refused_with_5_stops_at_once`] : la
   carte fait-elle de même ? Refaire l'essai avec un second goto refusé, cible sous l'horizon.
10. **Décalage de vitesse constant en alt-az, et la réponse de la visée au décalage de vitesse.**
    - *Essai* : poser ρ, puis δ, constants. La dérive mesurée par l'œil de Cyclops a-t-elle le
      signe et l'échelle du § 4.9 et du § 4.10, seconde sidérale comprise ? Près du zénith, à partir
      de quand l'écrêtage à ±16 fois le sidéral entre-t-il en jeu ?
    - *Et la réponse 2×2* (révision #154 ; étude E11 § 2.2). La carte traduit (ρ, δ) en vitesses
      d'axe par son propre modèle (`MountQueriesTracking.cpp:117-133, 136-168`) : sur un banc dont
      le modèle est faux, la même commande donne sur le ciel un mouvement tourné et mis à
      l'échelle. *Essai* : sur le banc d'E-1, à plusieurs pointages (bas à l'est, au méridien, haut
      vers le zénith, près du pôle), la carte seule (ρ = δ = 0) puis des échelons de ρ, puis de δ,
      chacun tenu plusieurs résolutions ; la variation de la vitesse de la visée, mesurée par l'œil
      de Cyclops, donne les deux colonnes de la réponse, à comparer à la réponse nominale
      (15 cos δ_cible ″/s par unité de ρ, 1″/s par unité de δ, fois 1,00273791). Cela fixe
      `‹vitesse d'axe max›` (dégradation § 3.2) et le départ de la calibration de la tenue.
11. **Résidu de position après un sync**, pour fixer `‹tolérance sync›`.
    - *Essai* : sync sur une position connue, puis relecture immédiate et répétée par `:GXAS#`, avec
      et sans décalage de vitesse.
12. **Arrondi de `strtod` sur la carte**, pour fixer `‹tolérance cible›`.
    - *Essai* : poser des valeurs à 9 décimales par `:SrL` et `:SdL`, puis comparer la relecture de
      `:GXAS#` à la valeur envoyée.
13. **Durée de la clôture d'une séance**, pour fixer `‹délai(:A<n>#)›` : la réponse de `:A<n>#`
    ne part qu'après l'ajustement à six paramètres (§ 4.14), et la boucle est bloquée pendant ce
    temps.
    - *Essai* : horodater l'envoi de `:A<n>#` et sa réponse, pour n = 4 à 7, pendant qu'un PC
      interroge `:GXAS#` sur l'USB ; noter le pire temps de boucle par `:GXDW#`.
14. **Durée de l'enregistrement**, pour fixer `‹délai(:AW#)›` : `:AW#` écrit une cinquantaine
    d'octets dans l'EEPROM, émulée en flash sur certaines cartes, avant de répondre (§ 4.16).
    - *Essai* : horodater `:AW#` et sa réponse ; puis redémarrer la carte et relire l'octet 1 bit 3.
15. **Les drapeaux GNSS autour de la montée.** La fausse monture a un GNSS depuis #132 : elle montre
    le mécanisme du firmware, les bits 1 à 4 qui tombent 2 s après la sortie de la maison (H7) ; le
    récepteur y est simulé, ses délais sont ceux du harnais.
    - *Essai* : sur une carte avec GNSS et un fix, lire l'octet 3 à la maison, juste après le départ
      du `:MA#` de la montée, puis 1 s et 3 s plus tard.
16. **L'heure de la carte sans GNSS, à travers une coupure.** L'heure vient de l'horloge temps réel
    du Teensy (`TelTimer.hpp:85-92`) ; qu'elle survive à une coupure dépend de l'alimentation de
    secours de la carte, absente du dépôt (H7). La fausse monture joue les deux cas ; elle suppose
    par défaut l'horloge gardée.
    - *Essai* : régler l'heure à la main par la raquette, couper la carte une minute, puis lire
      l'octet 6 à 11 de `:GXAS#`, sans GNSS ; puis avec le GNSS branché, à la maison, noter quand les
      bits 1 et 2 de l'octet 3 montent après la mise sous tension.
17. **L'attente d'une trame de la raquette derrière une séquence de la liaison**, sur la carte : la
    raquette portée attend 4 000 ms (§ 0, « Ce qui borne l'attente d'une trame relayée ») ; sur la
    fausse monture, le test `relay_wait_at_board_speed` de `liaison_tests` la mesure derrière le
    relais de la liaison, sans séquence du pointage encore (§ 0) ; celui de la raquette portée la
    mesurait aussi derrière le relais de #82, jusqu'à la sortie du driver (#364). *Remplace « le test
    `relay_wait_at_board_speed` de la raquette portée la mesure derrière le relais de #82, et, depuis
    1c, celui de `liaison_tests` » : seul le relais de la liaison reste [#364].*
    - *Essai* : la raquette portée, à travers le relais de la liaison, interroge `:GXAS#` pendant que
      la liaison joue ses séquences les plus longues (le sync, la clôture d'une séance) ; horodater
      chaque trame de la raquette et sa réponse, et compter les échecs qu'elle note.

**Les points 18 à 22 viennent de l'étape du guidage** (révision #154 ; étude E11 § 8.1, où ils
s'appelaient `[carte E11-1]` à `[carte E11-5]`, renumérotés ici à la suite). Ils se jouent sur le
banc d'E-1, la monture alt-az de l'humain et sa carte, avec la tenue (ticket K9) ; les lectures de
débogage qu'ils emploient (`:GXDP…#`, `:GXDR…#`, `:GXDB…#`) y sont envoyées par le PC sur l'USB, pour
lire les axes sans prendre le fil de Cyclops. Elles sont entrées dans l'ensemble fermé avec #202
(§ 3.1) ; les points 23 et 24 en viennent.

18. **Le délai d'une trame `:SXR…` au mouvement.** La trame recalcule les vitesses d'axe et le
    pas de suivi sur-le-champ (`Command_SX.cpp:290-292` ; `MountQueriesTracking.cpp:191-192` ;
    `MountAxes.cpp:23-31`) [test `sxr_changes_the_axis_rates_in_the_loop_turn_that_reads_it`].
    [I] La consigne avance au premier tour de boucle après le tick sidéral
    suivant, un centième de seconde sidérale au plus (`Timer.cpp:263` ; `Application.cpp:216-224` ;
    `MountQueriesTracking.cpp:346-357`) : avec les 4 ms de ligne d'une trame de 23 octets, de
    l'ordre de 15 ms plus un tour de boucle. Cela fixe
    `‹stabilisation›` (dégradation § 3.2).
    - *Essai* : horodater l'envoi de `:SXRr` et le premier pas à la nouvelle cadence, aux broches
      STEP, à l'analyseur logique ; à défaut, la position d'axe lue en rafale par `:GXDP0#` sur
      l'USB (`Command_GX.cpp:496-497`).
19. **L'écrêtage à ±16 fois le sidéral, vu sur la carte.** Il est silencieux : `:GXAS#` relit ρ et δ
    tels que posés, pas la vitesse d'axe (`MountQueriesTracking.cpp:166-167` ; § 4.9)
    [test `near_the_zenith_an_axis_rate_is_clipped_at_16_in_silence`].
    - *Essai* : une cible qui passe près du zénith, la tenue en marche ; lire `:GXDR1#` et `:GXDR2#`
      sur l'USB (`Command_GX.cpp:475-476`), les vitesses d'axe demandées, et noter où elles
      atteignent ±16.
20. **Le jeu mécanique de chaque axe, et la compensation de la carte qui le traverse.** Pendant la
    traversée du jeu configuré, la consigne de suivi de l'axe ne bouge pas
    (`MountQueriesTracking.cpp:352-355`)
    [test `during_a_backlash_traversal_the_axis_and_its_consigne_stand_still`].
    Ensuite, suivi actif et hors goto, **l'axe rattrape sa consigne**, à 8 fois le sidéral
    (`Timer.cpp:207-225` ; `Axis.hpp:89-90`)
    [test `after_a_backlash_traversal_the_axis_catches_up_its_consigne_at_8_times_sidereal`] :
    **sa consigne, pas le ciel**. Gelée pendant la traversée, la consigne a perdu le chemin du ciel
    de cette durée, et la carte ne le lui rend pas. En suivi régulier, il ne reste à rattraper que
    quelques pas, la consigne ayant gelé avec l'axe ; l'écart est plus grand quand la consigne a
    avancé avant que la traversée commence, une boucle bloquée au moment de l'inversion par exemple
    (`MountQueriesTracking.cpp:353`, `fstep × elapsed`). Un jeu que la carte ne connaît pas, elle ne
    le voit pas.
    Cela fixe `‹vitesse d'axe proche de zéro›` et `‹zone morte›` (dégradation § 3.2).
    - *Essai* : inverser chaque axe à vitesse de suivi ; mesurer par l'œil de Cyclops le temps
      d'immobilité de la visée ; régler le jeu configuré, refaire ; lire `:GXDB0#` à `:GXDB3#` sur
      l'USB (`Command_GX.cpp:462-465`), la traversée en cours et ses pas.
21. **L'erreur périodique de chaque axe** : son amplitude, sa période (un tour de poulie, une dent).
    - *Essai* : la carte seule (ρ = δ = 0) sur une scène sidérale — une scène fixe n'éprouve rien
      —, puis sur le ciel ; l'écart résiduel de la visée, analysé en fréquence.
22. **L'occupation du fil par la tenue** : deux poses et une relecture à chaque mise à jour, environ
    une par seconde (§ 6.4), et son effet sur l'attente des trames de la raquette ([carte 17]). Cela
    décide aussi si le bail se renouvelle sans trame (§ 6.4, étape 4).
    - *Essai* : pendant une tenue, la raquette portée active derrière le relais, relever `waited_ns`
      et `ran_ns` de chaque opération et l'attente des trames du relais
      (`7_Docs/contrat-socket-liaison.md` §§ 4.3, 10.4) ; compter les échecs de la raquette.
23. **Le coût sur le fil des lectures de la boucle** (§ 3.3) : la latence de la carte pour chacune,
    et l'occupation du fil d'une cadence de lecture, avec ce qu'elle fait à l'attente des trames de la
    raquette ([carte 17]). Le § 3.3 n'en donne que le temps de ligne. Cela fixe la cadence de lecture
    de l'angle moteur par la tenue.
    - *Essai* : comme au point 1, horodater 1 000 échanges de chacune des lectures du § 3.1, sans autre
      client puis avec un PC qui interroge `:GXAS#` ; puis lire l'angle des deux axes et `:GSL#` à
      5 Hz pendant que la raquette portée passe par le relais, et relever `waited_ns`, `ran_ns` et
      l'attente des trames du relais, comme au point 22.
24. **`:GVb#`, `:GVB#` et `:Gf#` sur la carte de l'humain.** `:GVb#` et `:GVB#` rendent les constantes
    avec lesquelles son firmware est compilé : la fausse monture rend `3#` et `240#` (§ 3.1, fait 6),
    pas ce que la carte de l'humain rendra. `:Gf#` s'imprime par le `dtostrf` du cœur Teensyduino,
    absent du dépôt, que la fausse monture remplace (`4_Firmware/fake-mount/board/shim/arduino.h`).
    - *Essai* : lire `:GVb#`, `:GVB#` et `:Gf#` ; comparer aux drivers montés et à la carte
      (constat 31).
25. **Les patchs 0004 et 0005 sur la carte de l'humain** (§ 3.4). La carte cible est 1.6.12 plus ces
    deux patchs ; la fausse monture les exécute sur l'hôte, où les interruptions ne coupent jamais
    une commande : le verrou unique de `:GXDS#` et l'échéance du bail sous la charge réelle de la
    boucle ne s'y voient pas.
    - *Essai* : flasher la carte de l'humain avec 1.6.12 plus 0004 et 0005 ; vérifier que `:GXRL#`
      répond `0,00000,-,0#` et `:GXDS#` 56 chiffres ; lire `:GXDS#` à 10 Hz pendant le suivi, puis
      pendant une inversion avec du jeu, et vérifier que `micros()` avance de la période de lecture
      et que `pos + backlash_movedSteps` avance sans saut ; armer le bail à 2 000 ms sur un
      décalage, couper le Pi, et relire dans `:GXAS#`, sur l'USB, les vitesses d'avant le
      décalage à l'échéance.

## 11. Pour la fausse monture

Ce paragraphe disait ce qu'une imitation du firmware devait reproduire. La fausse monture
(`4_Firmware/fake-mount/`) n'imite plus : c'est le firmware du commit cité, plus les patchs 0004 et
0005 de TeenAstro qui font la carte cible (§ 3.4), compilé sur l'hôte, en
temps virtuel, sur ses deux ports série. Tout ce que décrivent les §§ 2 à 7 y est donc par
construction, sauf ce qui dépend du cœur Teensyduino et du matériel, absents du dépôt : son
`README.md` dit ce qui est simulé (le focuser, le GNSS, les tampons de l'UART, le démarrage), et où
le firmware contredit `7_Docs/`.

Pour que les suites hôte du client de Cyclops prouvent quelque chose, elles doivent pouvoir y
provoquer au moins :
- **l'analyseur de trame du § 2.1** : octets ignorés, rejet silencieux d'une trame qui ne commence
  pas par `:`, tampon qui ne se vide qu'au `#`, ACK seul qui répond ;
- **le refus silencieux de `:CM#`**, et sa garde exacte (§ 4.7) ;
- **les lectures laxistes** : `:SrL` vide qui vaut 0, et la lecture de repli de `:SXRr` et `:SXRd`
  par préfixe décimal (§§ 4.5, 4.9) ;
- **l'état unique et partagé** : deux cibles, deux décalages de vitesse, un état de goto, un état de guidage,
  une séance d'alignement, modifiables entre deux trames de Cyclops par un « autre client » sur
  l'USB, piloté par le test ;
- **la relecture de ρ en fl(1 − fl(1 − ρ))**, et le retour au mode sidéral quand les deux décalages
  de vitesse sont nuls (§ 4.9) ;
- **les codes de `:MS#` et de `:MA#`** que le firmware peut rendre, y compris `;`, `<`, `>` et `?`,
  et l'effet d'un goto sur un goto (§§ 4.8, 4.12) ;
- **le paquet `:GXAS#` entier** (§ 5.3), avec sa somme de contrôle, et la possibilité d'en corrompre
  un octet ;
- **les délais** : réponses lentes, réponses en retard après le délai de Cyclops, octets orphelins ;
- **une version annoncée autre que celle qu'elle compile**, 1.6.11 pour la garde de H1 qui
  l'accepte, toute autre pour celle qui la refuse ;
- **le côté de pilier consommé et la séance `:AA#`**, pour les détections du § 6.2 ;
- **la séance par étoiles** (§§ 4.13 à 4.17) : sa clôture, sa qualité relue, une étoile étrangère ou
  égarée, l'abandon, l'enregistrement, et le modèle qui revient d'un redémarrage, ou pas ;
- **une maison sous l'altitude minimale** (H10) ;
- **un GNSS**, absent, sans fix, ou avec un fix dont l'heure diffère de celle de la carte (H7) ;
- **l'horloge de la carte à travers une coupure**, gardée ou perdue [carte 16].

Les faits de ce contrat marqués [test `nom`] y sont tenus par les tests de la fausse monture.

## 12. Désaccords entre le code et les sources secondaires

Le contrat est parti de quatre sources secondaires, tenues hors de ce dépôt :
- **l'étude E3**, « quel client imiter, vu depuis TeenAstro » (2026-10-11), écrite sur le commit
  `efe66bd` (1.6.11) ;
- **le rapport #17**, « push-to par sync sur `Serial1` » (2026-10-10), écrit sur `Release_1.6` @
  `b26b7747`, déjà en 1.6.11 ;
- **le rapport #21**, « protocole raquette ↔ carte principale » (2026-10-11), écrit sur
  `Release_1.6_ESP32_clean` @ `f30d5156` ;
- **le registre des bugs** du dossier de transfert TeenAstro (2026-10-11), dont les identifiants sont
  de la forme `B-nn`.

Sa révision du 2026-10-15, pour OPM, est partie de trois autres, tenues hors de ce dépôt elles
aussi :
- **la note OPM**, « One-Push Mount : le démarrage en un appui », révision 2 (2026-10-14), écrite sur
  une archive de `Release_1.6` sans commit épinglé ;
- **la note de vérifications** sur sources (2026-10-15), écrite sur la même archive ;
- **la revue** de ces deux notes contre le firmware `efe66bd` et la fausse monture (2026-10-15).
  Elle corrige déjà plusieurs points des deux notes ; la ligne le dit quand c'est le cas.

Sa révision du 2026-10-17, pour la liaison du démon, part de quatre documents de l'atelier, tenus
hors de ce dépôt : la spec (révision du 2026-10-17 : § Frontière, § Pointage, H4, § Dégradation), le
plan du démon (assemblage, points 0, 1 et 7), l'étude E9 de l'interface (§ 5) et l'étude E8 du
serveur LX200 (§ 4). Ce sont surtout des arbitrages, repris comme tels. Leurs affirmations sur le
firmware que cette révision reprend ont été relues ; aucune n'est contredite par le code. Une
suggestion qu'il rend dangereuse, celle d'E8 § 4.2 (« `:Q#` abandonne la séquence interne et arrête
la carte », marquée [D] par l'étude), est traitée au § 13.1 et à la [proposition 4].

Sa révision #202, pour les lectures de la boucle (§§ 3.1 à 3.3), part de deux documents de
l'architecte de Cyclops, tenus hors de ce dépôt : la synthèse « le modèle de la boucle fermée »
(2026-10-18, §§ 1, 3, 4 et 6), et son annexe A, l'inventaire des primitives du port raquette, lu dans
le firmware 1.6.11. Leurs lignes ont été relues dans `dbf2e36`.

Toute affirmation de ces sources reprise ici a été relue dans le code de `efe66bd`, et celles qui
citent les quatre fichiers que change `dbf2e36` l'ont été de nouveau (#205) : seule la ligne 10 en
bouge. Ce tableau
recense celles que le code contredit, avec ce que la source affirmait, pour qu'on puisse juger sans
elle. Les affirmations relues et confirmées n'y figurent pas. Les marques [I] et [carte n] gardent
leur sens du § 0.

| # | Source et endroit | Ce que la source affirme | Ce que dit le code de `efe66bd` | Effet sur ce contrat |
|---|---|---|---|---|
| 1 | E3 § 3.4, § 8.3, § 10 point 3 | Envoyés d'un seul bloc, `:SrL…#:SdL…#:CM#` seraient traités en trois tours de boucle consécutifs, sans commande USB intercalée, à vérifier sur carte [I] | La carte ne prend une trame qu'à la réception de son `#` (`CommandSerial.cpp:29-61`). La trame suivante de Cyclops met environ 3 ms à arriver, et la priorité de `Serial1` ne vaut que pour une trame déjà prête (`Command.cpp:63-64`). Une trame USB complète pendant ce temps est donc servie entre les deux. De plus, l'échec d'une trame du bloc ne se voit qu'après l'exécution des suivantes | Aucun envoi groupé (D2). L'essai sur carte proposé n'a plus d'objet pour Cyclops |
| 2 | E3 § 1.3 et § 7.1 ; registre B-06 ; rapport #21 § 2.5 | Les gotos rendent les codes 0 à 17, et les codes 11 à 17 arrivent comme `;` à `A` | `:MS#` ne rend jamais 16 ni 17 : ces erreurs sont effacées avant le contrôle (`MountGotoSync.cpp:413-414`). Il ne rend jamais 13 : l'erreur « capteur de limite » n'est jamais levée. Il ne rend 11 que pour des moteurs désactivés : l'erreur « défaut moteur » dépend d'un drapeau jamais écrit (`Axis.hpp:12` ; `MountQueriesTracking.cpp:368-370`). Restent 11, 12, 14 et 15 | Table du § 4.8 ; § 5.3, octets 2 et 4 ; constat 13 du § 9 |
| 3 | E3 § 4.1 ; rapport #21 § 6.3 | `:ST…#` efface le décalage de vitesse, comme les commandes `:T…#` | `:ST…#` ne remplace que la vitesse en angle horaire (`Command_S.cpp:313`). Il laisse le décalage de vitesse en Dec et le mode de suivi, et ne relance pas le calcul : le changement prend effet au recalcul suivant, chaque seconde sidérale (`MountQueriesTracking.cpp:363-364`) | §§ 4.9 et 4.10, « ce qu'un autre client peut y faire » |
| 4 | E3 § 4.1 | Après un décalage de vitesse, l'octet 0 bits 2-3 de `:GXAS#` vaut 3, le mode « cible » | Le mode revient à 0, sidéral, dès que la vitesse en angle horaire vaut exactement 1 et le décalage de vitesse en Dec exactement 0 (`MountQueriesTracking.cpp:172-173`). C'est le cas après l'annulation des deux décalages de vitesse | §§ 4.9 et 6.4 |
| 5 | E3 § 4.1 ; rapport #21 § 5.2 et § 6.3 | `:SXRd` et l'octet 76 de `:GXAS#` sont en secondes d'arc par seconde | [I] En secondes d'arc par **seconde sidérale** : la dérive est calculée sur une fenêtre de 60 unités, dans un calcul dont les vitesses sortent en multiples du sidéral (`MountQueriesTracking.cpp:132-133, 138, 147`). L'écart est de 0,27 % [carte 10] | § 4.10 |
| 6 | Rapport #21 § 6.3 | Pour une valeur illisible, `:SXRr` lit « 0 pour du texte, soit le sidéral » | La lecture de repli est un `strtod` (`Command_SX.cpp:285-289`) : le texte se lit comme son préfixe décimal. Les 16 chiffres hexadécimaux d'un `double` commencent souvent par un chiffre. Une trame qui a perdu un chiffre se lit alors comme ce chiffre, soit un décalage de vitesse de plusieurs fois le sidéral | Forme canonique du § 4.9 (octet 0 à 0xff) ; § 2.6 |
| 7 | Rapport #17 § 8.1 et § 8.3 ; registre B-81 ; rapport #21 § 2.2 | Au-delà de 27 caractères, la trame est rejetée sans réponse ; le pointeur reste bloqué à 27 | [I] L'octet écrit hors du tableau est, par l'ordre des déclarations, l'index du tampon lui-même (`Command.h:38-40` ; `CommandSerial.cpp:42-46`), remis à 0. Une trame de 28 octets est rejetée, mais la suite d'une trame plus longue est lue comme une nouvelle trame [carte 8] | § 2.1 |
| 8 | Rapport #17 § 8.1 | Le délai de réponse vaut au plus la fin de la trame, plus une boucle et une éventuelle commande USB, plus le temps de ligne | Une commande focuser, venue de n'importe quel client, bloque la boucle jusqu'à 500 ms (`Command_Focuser.cpp:86-121`) ; `:GXAS#` avec focuser, 20 ms (`Command_GX.cpp:201-207`). Le délai d'une réponse n'est pas borné par Cyclops | D3 : un délai expiré n'est pas un refus |
| 9 | Registre B-99 ; rapport #21 § 5.2 | Lire `:GXAS#` fait avancer la séance d'alignement, qui dépend donc de la présence d'un client qui interroge l'état | La phase d'alignement n'est lue par aucune garde. Ses seuls lecteurs sont `:GXAS#` lui-même et l'abandon d'un goto (`Command_GX.cpp:237` ; `MountMoveTo.cpp:118-119`). L'effet est sur ce qu'affichent les clients, pas sur la commande. E3 § 7.1 le disait déjà | § 5.1 ; constat 9 du § 9 |
| 10 | E3 § 4.6 | Le mouvement sans fin des boutons et de `:M1`/`:M2` se lit en `MountGuiding.cpp:168-174` et `176-192` | Le fichier n'a que 174 lignes. Le mouvement sans durée est en `MountGuiding.cpp:133-157` : les états « boutons » et « vitesse d'axe » avancent la consigne sans décompte. À `dbf2e36` (1.6.12), cette avance est dans l'interruption sidérale, `Timer.cpp:287-306` (H1) | Citation du § 8 ; la conclusion de E3 est inchangée |
| 11 | E3 § 7.1 | Les lignes 51, 121, 170, 220, 292, 300, 307, 340 et 350 de `Command_A.cpp` sont des « lecteurs » de la phase d'alignement | Ce sont des écritures. Les seuls lecteurs sont ceux du point 9 | La conclusion de E3 (aucune garde ne lit la phase) est inchangée |
| 12 | Note OPM § 2 (tableau et « trois faits »), § 5.3, § 5.5 | `:A*,r<n>#` ouvre une séance « là où est le tube », qui se clôt à l'étoile n. `:A0,r<n>#` est écarté parce qu'il passe par la maison sans la vérifier | `:A*,r<n>#` ne se clôt jamais : sa première étoile n'amorce que le modèle à deux étoiles, et une amorce de trop à la troisième remet le modèle à « pas prêt » (`Command_A.cpp:219, 263-309` ; `libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:97-123`) [test `a_star_session_opened_at_target_never_closes`]. `:A0,r<n>#` se clôt, et la maison n'atteint pas le modèle : la première étoile resynchronise la monture sur la cible (`Command_A.cpp:263-264`) [test `the_a0_session_closes_on_a_valid_model`]. La revue le corrige | §§ 4.13, 4.14 ; § 8 ; constat 14 |
| 13 | Note OPM § 4 ; note de vérifications A1 ; revue § 2.4 | Le modèle valide se lit à l'octet 1 bit 3 (la note OPM : il n'est pas exposé) | Il s'y lit, mais ce bit vaut 1 dans une séance ouverte dès la deuxième étoile (`Command_A.cpp:294`) [test `the_model_reads_valid_from_the_second_star_of_an_open_session`] : seul, il ne dit pas qu'une séance est close. Aucune des trois sources ne le dit | §§ 4.14, 4.16, 4.17 ; constat 18 |
| 14 | Revue § 2.3 ; registre B-104 | `:AW#` sur un modèle non valide efface le modèle enregistré | Vrai du code (`EEPROM.cpp:395-424`) [test `aw_on_a_model_not_valid_saves_no_model`]. [I] Mais sur le fil, un modèle non valide ne suit que des chemins qui ont déjà effacé le modèle enregistré (`EEPROM.cpp:286-304`). Le piège réel est l'inverse : un `:AW#` dans une séance ouverte, dont le bit 3 vaut 1 | § 4.16 |
| 15 | Revue § 2.4 ; registre B-105 | Si l'ajustement final échoue, le firmware revient au modèle à deux étoiles et garde le dernier RMS | Vrai du code (`Command_A.cpp:98-120`). [I] À la clôture d'une séance `:A0,r<n>#`, n ≥ 4, `fitRigidWork` ne peut pas rendre faux ; l'échec qui reste est un RMS non fini (`TeenAstroCoordConv.cpp:700-704, 743-755, 820-821`) | § 4.17 |
| 16 | Note OPM § 2 ; note de vérifications A3 | `:MA#` fait un goto en coordonnées d'instrument, sans dépendre du modèle. Ses codes : 0, 1, 4 « inatteignable », 6 | `:MA#` passe par le modèle courant (`MountGotoSync.cpp:317-349`) [test `ma_aims_in_the_frame_of_the_current_model`], comme la revue le dit. Ses codes sont ceux de `:MS#` : 4 veut dire parqué, et s'y ajoutent 5, 7, 8, 11, 12, 14 et 15 (`MountGotoSync.cpp:364-421`) | §§ 4.8, 4.12 |
| 17 | Revue § 2.5 ; registre B-108 | Les codes de `:MA#` : 4, 5, 6, 7, 8 et 11, « défaut moteur » | S'y ajoutent 1, sous l'altitude minimale, et 12, 14 et 15, l'erreur de monture (`MountGotoSync.cpp:373-374, 415-416`). 11 vient de moteurs désactivés : le défaut moteur n'est jamais levé (§ 4.8) | § 4.12 |
| 18 | Note de vérifications A4 | Le parcage enregistre aussi le modèle (`MountParkHomeController.cpp:43`) | Cette ligne est dans `setPark()`, qui définit la position de parc (`:hQ#`, `Command_h.cpp:52-54`), pas dans le parcage (`:hP#`), qui n'enregistre rien. La revue le corrige | § 4.16 ; § 7 |
| 19 | Note de vérifications A2 et § D | L'octet 3 bit 3 à 0 veut dire que la base a bougé de plus de 60 m ; `:gs#` entre alors dans le contrat | Le drapeau part à 0, ne se recalcule que sur des fix frais, à la maison ou parqué, et tombe sur un écart d'altitude GNSS de plus de 30 m (`Command_GNSS.cpp:33, 135-163`). `:gs#` efface le modèle (`Command_GNSS.cpp:168-196`). La revue le corrige | H7 ; § 8 |
| 20 | Note OPM § 8 | Un `:GXAn#` qui ne reflète pas l'étoile envoyée dit un refus silencieux du firmware | Seul `:A3#` hors séance par étoiles est refusé (`Command_A.cpp:254-257`) [test `a3_outside_a_star_session_is_refused_in_silence`] ; tout autre `:A<k>#` agit, et k n'est comparé à rien (`Command_A.cpp:237`). Un `:GXAn#` inattendu dit une étoile étrangère ou perdue. La revue le corrige | § 4.14 |
| 21 | Note OPM § 2, § 5.2 étape 9 | `:AB#` abandonne la séance en effaçant les références, sans autre dommage | `:AB#`, comme l'ouverture d'une séance, efface aussi le modèle enregistré (`Command_A.cpp:345-356` ; `EEPROM.cpp:286-304`) [test `a0_and_ab_erase_the_saved_model`]. La note de vérifications (A5) et la revue le disent | §§ 4.13, 4.15 ; § 6.7 |
| 22 | Synthèse de la boucle fermée, § 1 (« L'angle moteur ») | L'angle de l'arbre vaut `pos + backlash_movedSteps` ; seul `pos` est réécrit sans mouvement, par les syncs, le recalage par codeurs et `updateRatios`. L'annexe A, § 4, ajoute que `:SXMB` remet la position dans le jeu à 0 | La position dans le jeu est réécrite aussi par `updateRatios` (`MountQueriesTracking.cpp:419-420, 430-431`), et une impulsion de guidage qui inverse un axe la porte à l'autre bout sans un pas (`Timer.cpp:342, 382` ; `Axis.hpp:181-211`) [test `a_backlash_write_or_a_reversing_guide_pulse_moves_the_backlash_position_without_a_step`] | § 3.2 ; constat 30 |

## 13. La liaison du démon : la voie de l'utilisateur, les trames de la raquette

Ce paragraphe complète le § 0 (« La liaison du démon ») pour les deux sources de la liaison qui ne
sont pas le pointage. Les marques sont celles du § 0, [proposition n] comprise.

### 13.1 La voie de l'utilisateur

**La règle** [arbitrage de l'architecte, 2026-10-17 ; spec de l'atelier, § Frontière ; étude E9,
§ 5.3].
- **Une action, jamais une trame.** L'écran de Cyclops et le panneau du téléphone demandent une
  action de l'interface ; ni l'un ni l'autre n'envoie de LX200. La liaison **construit** les trames
  de l'action d'après la table ci-dessous, et d'après elle seule. La table est fermée par
  construction : une action qui n'y est pas n'émet rien.
- **Les gardes du relais** s'y appliquent (§ 0) : la trame passe entre deux séquences du pointage,
  entière ; aucune de la table n'est de celles que le relais arrête ; ce qui la suit est relu.
- **Avant d'émettre**, un `:GXAS#` de moins de `‹fraîcheur›` (dégradation, § 3.2) montre l'état que
  la ligne demande. Sinon l'action est refusée, avec le motif de l'interface (étude E9, § 5.4), et
  rien ne part.
- **Après**, l'action n'est jugée que sur un `:GXAS#` relu (G1 de la dégradation) : aucune trame de
  la table ne répond (`Command.cpp:115` : leur réponse reste vide). Une trame que la carte ignore ne
  se voit qu'à la relecture, et l'action est alors refusée, avec le motif que la relecture donne.
- **Une trame de la voie n'est jamais celle du pointage**, et le pointage n'en emprunte aucune : ni
  `:M…#`, ni `:Q…#`, ni `:R…#` n'entrent dans l'ensemble fermé du § 3 (§ 8).

**Sa table, pour les actions qu'appellent les points 1 à 4 du plan du démon** : les mouvements et
les vitesses (les pages d'état de l'écran, le centrage d'une étoile dans OPM et dans la sync du
décalage œil–tube), et l'arrêt. Les trames sont celles que la raquette envoie pour les mêmes gestes
(`TeenAstroSHC/SmartController.cpp:565-607` ; `TeenAstroSHC/Actions_Tel.cpp:19, 39, 43` ;
`libraries/TeenAstroLX200io/src/LX200Client.cpp:753-761, 777-782`).

| Action | Trames, dans l'ordre | Source dans le firmware | Ce qu'elles changent | Exigé avant, dans `:GXAS#` ; sinon le refus | Relu après |
|---|---|---|---|---|---|
| `move`, `start`, direction d, vitesse v (0 à 4) | `:R<v>#` si l'octet 1 bits 0-2 ne vaut pas v ; puis `:M<d>#`, soit `:Mn#`, `:Ms#`, `:Me#` ou `:Mw#` | `Command_R.cpp:9-38` ; `Command_M.cpp:158-180` ; `MountMove.cpp:40-75, 120-148` | l'axe part à la vitesse de rappel v (`MountMove.cpp:65-66`), **sans durée** (`:72`) : il avance jusqu'au `:Q<d>#` (§ 8). Le guidage passe à « boutons » (`:69`), et pendant ce temps le `:CM#` du pointage est refusé (§ 4.7), son `:MS#` répond `7` (§ 4.8). « À la maison » est effacé (`:71`). En alt-az, `n` et `s` mènent l'axe 2, la hauteur, dans un sens qui dépend du côté de pilier ; `e` et `w` l'axe 1, l'azimut (`Command_M.cpp:158-180`). Aucune écriture EEPROM | non parqué (octet 0 bits 4-5 = 0), aucun goto (octet 0 bit 1 = 0, octet 100 bits 5-7 = 0), moteurs actifs (octet 5 bit 3 = 1), pas de push-to (octet 5 bit 2 = 0), guidage aucun ou « boutons » (octet 3 bits 5-7 = 0 ou 3) : la carte ignore la trame sinon (`MountMove.cpp:42-47`) ; aucune séance `:AA#` relayée ouverte. Refus : `mount_busy`, `push_to`, `hypothesis_broken`, `handset_session` ; pendant une procédure de Cyclops, [proposition 13] | octet 3 bits 5-7 = 3 et octet 1 bits 0-2 = v. Guidage relu à 0 : la carte a ignoré la trame ; refus, avec le motif relu. Vitesse relue autre que v, guidage à 3 : un déplacement de l'autre axe courait déjà, la carte a gardé sa vitesse (`Command_R.cpp:35`), et le déplacement part à celle-là ; le démon le dit |
| `move`, `renew` | aucune | — | relance le garde-fou de l'action, `‹garde-fou mouvement›` (0,5 s, étude E9 § 5.3) | — | — |
| `move`, `stop` ; ou garde-fou expiré ; ou connexion du panneau perdue | `:Q<d>#`, soit `:Qn#`, `:Qs#`, `:Qe#` ou `:Qw#` | `Command_Q.cpp:20-29` ; `MountMove.cpp:30-37` ; `Timer.cpp:309-312` | l'axe freine ; le guidage revient à « aucun » quand les deux axes sont au repos. La trame est ignorée parqué ou en goto, et sans effet sur un axe qui ne bouge pas | rien : elle part toujours | octet 3 bits 5-7 = 0 dans `‹délai freinage›`. Sinon, `:Q<d>#` de nouveau, sans effet sur un axe déjà arrêté (`MountMove.cpp:34-35`), au plus `‹N arrêts›` fois ; puis, si aucun goto n'est relu, `:Q#`, qui hors goto arrête les deux axes et garde le suivi (`Command_Q.cpp:9-19`). Jamais `:Q#` sur un goto relu (constat 27 du § 9). Cette ligne existe depuis 1c, émise par la liaison pour les [propositions 10 et 11] ; `‹N arrêts›` compte les `:Q<d>#` envoyés en tout [test `the_stop_line_never_sends_q_on_a_goto_read`] [test `the_stop_line_ends_with_q_when_no_goto_is_read`] |
| `rate.set` v | `:R<v>#` | `Command_R.cpp:9-38` ; `MountQueriesTracking.cpp:195-226` | la vitesse de rappel des déplacements à la main, partagée avec la raquette ; aucune écriture EEPROM | aucun goto, aucun guidage (octet 0 bit 1, octet 100 bits 5-7, octet 3 bits 5-7 à 0) : la carte ignore `:R<v>#` tant que `isSlewing()` est vrai (`Command_R.cpp:35` ; `MountQueriesTracking.cpp:35-38`). Refus : `mount_busy` | octet 1 bits 0-2 = v (`Command_GX.cpp:98, 106`) |
| `pointing.stop` | **aucune** [proposition 4] | — | le démon lâche sa cible et arrête sa propre séquence ; un goto de la carte déjà lancé va à son terme, comme la montée d'OPM (dégradation, § 4.6) | — | — |

**Les autres actions de l'interface**, et à qui elles reviennent (étude E9, § 5.3) :

| Actions | Qui émet | Trames |
|---|---|---|
| `init.start`, `init.abort`, `sync.start`, `procedure.go`, `procedure.centered`, `procedure.abort` | **le pointage** | celles de l'ensemble fermé, sous les gardes du § 8 et selon les §§ 6.2 à 6.8 : `:SrL`, `:SdL`, `:MS#`, ou `:Sz`, `:Sa`, `:MA#`, pour aller à une étoile (`procedure.go`) ; `:A0,r<n>#`, `:A<k>#`, `:AW#`, `:AB#` pour une séance de Cyclops, et `:AB#` pour l'abandonner ; les lectures. Leurs dégradations sont celles de la dégradation, §§ 5 et 10 |
| `procedure.choose_star`, `offset.clear`, `camera.set`, `focus.subscribe`, `screen.toggle`, `screen.set` | personne | aucune |
| `teenastro.read`, `teenastro.set`, `teenastro.do` (la partie TeenAstro du panneau, les pages de l'ESP refaites) | la voie | **leur table viendra avec la webapp** (plan du démon, point 6), en reprenant la table de couverture du driver INDI de #82 (`4_Firmware/indi_cyclops_teenastro/COVERAGE.md` au commit `8b1c9f1`, le driver sorti du dépôt au #364) ; elle n'est pas dans ce contrat. Le code des pages de l'ESP n'est pas dans ce dépôt |

Dans un centrage (OPM, sync du décalage œil–tube), le joystick de l'écran demande `move` et le clic
long `rate.set` (étude E9, § 2.2) : ce sont les lignes de la table, sous les mêmes gardes.

Les paramètres `‹garde-fou mouvement›`, `‹délai freinage›` et `‹N arrêts›` sont à la dégradation,
§ 3.2.

### 13.2 Ce que la liaison lit des trames de la raquette

**La règle** [arbitrage de l'humain et de l'architecte, 2026-10-17 ; spec de l'atelier, § Pointage].
Le démon classe chaque geste de la raquette, et du panneau, **par son effet sur le tube**, lu dans le
firmware :
- le geste **mène le tube vers une cible du ciel** (goto en AD/Dec, goto vers la cible utilisateur
  `:MU#`) → **la cible de Cyclops**, qu'il centre puis tient ;
- un **déplacement à la main pendant une tenue** → **recadre** : la position au relâché devient la
  cible ; le décalage œil–tube ne change pas ;
- le geste **mène le tube ailleurs** (goto en hauteur-azimut, retour maison, parc) → Cyclops
  **lâche** sa cible, sans recentrer, **et le dit** ;
- le geste **ne bouge pas le tube** (les syncs, dont ceux sur la maison et le parc, les réglages) →
  **relayé**, sous les gardes du relais ; Cyclops garde sa cible et son décalage œil–tube, et relit l'état ;
- **pendant une séquence de Cyclops**, les gardes du relais décident : la trame attend la fin de la
  séquence (§ 0, « sérialisation »), puis la règle s'applique, et la séquence suivante relit ce que la
  trame a changé.

**Comment la liaison le lit.** Elle voit chaque trame relayée, entière, et sa réponse. Elle ne
déduit rien du texte d'une trame qu'elle puisse relire : une cible se lit dans `:GXAS#`, octets 52 à
67, relu après la réponse `0` du goto ; un goto accepté, à sa réponse, puis à l'octet 0 bit 1 et à
l'octet 100 bits 5-7 ; un déplacement relâché, au guidage relu à 0 après le `:Q<d>#` relayé.

| Chemin de la raquette | Source dans la raquette | Trames | Ce qu'en fait la carte | Ce que fait le démon |
|---|---|---|---|---|
| **goto en AD/Dec** : catalogues, système solaire, coordonnées J2000 ou JNow ; l'étoile proposée d'une séance d'alignement de la raquette | `TeenAstroSHC/Actions_SyncGoto.cpp:58-64, 232-317, 395-449` ; `libraries/TeenAstroLX200io/src/LX200Navigation.cpp:18-72` | avant, des lectures : `:GXT1#`, et pour une planète `:GXT0#`, `:Ggf#`, `:Gtf#` (`LX200Navigation.cpp:21, 36, 56-63` ; `LX200Client.cpp:355-415`) ; puis `:SrL<ra>#`, `:SdL<dec>#`, `:MS#` (`LX200Client.cpp:659-682, 572-588`) | la cible remplacée (§§ 4.5, 4.6), puis le goto (§ 4.8) : s'il est accepté, le suivi démarre | réponse `0` : **la cible de Cyclops** est la cible relue ; il la centre puis la tient. Réponse refusée : le tube n'a pas bougé, Cyclops garde sa cible s'il en tenait une. Pendant un goto en cours, [proposition 3]. Pendant une séance d'alignement de la raquette, [proposition 6]. Pendant une séance d'OPM, la dégradation (S46) l'interrompt d'abord |
| **goto vers la cible utilisateur** | `Actions_SyncGoto.cpp:66-67` ; `LX200Client.cpp:715-727` | `:MU#` | la cible relue de l'EEPROM, puis le goto, et le suivi s'il est accepté (`Command_M.cpp:225-242`) ; l'AD relue est quinze fois trop petite (constat 26 du § 9) | réponse `0` : **la cible de Cyclops** est la cible relue, celle que vise la carte. Refusée : comme ci-dessus |
| **goto en hauteur-azimut** : coordonnées Alt Az, et les quatre points de l'horizon N, S, E, O | `Actions_SyncGoto.cpp:107-129, 451-465` ; `LX200Client.cpp:684-713` | `:Sz<DDD*MM:SS>#`, `:Sa<sDD*MM'SS>#` (`LX200Client.cpp:543-555`), qui ne sont pas sous la forme canonique du § 4.11 : relayés tels quels ; puis `:MA#` | la cible en hauteur-azimut (§ 4.11), puis le goto, sans démarrer le suivi (§ 4.12) | réponse `0` : Cyclops **lâche** sa cible, sans recentrer, et le dit. Refusée : il la garde |
| **retour maison** | `Actions_SyncGoto.cpp:69-70` (menu Goto) ; `LX200Client.cpp:608-622` | `:hC#` | refusé (`0`) moteurs coupés, parqué, en erreur ou en mouvement ; sinon le suivi s'arrête et la monture va à la maison, puis s'y resynchronise, cibles à 0/0, axes coupés (`Command_h.cpp:19-25` ; `MountParkHomeController.cpp:251-279, 281-307`) | réponse `1` : Cyclops **lâche** sa cible, et le dit. `0` : il la garde |
| **parc** | `Actions_SyncGoto.cpp:72-73` ; `LX200Client.cpp:624-638` | `:hP#` | `1` si le parc part, ou si la monture est déjà parquée ; `0` sans parc enregistré, en mouvement, en erreur, moteurs coupés ; le suivi s'arrête ; à l'arrivée, parquée, axes coupés, état de parc à l'EEPROM (`Command_h.cpp:45-51` ; `MountParkHomeController.cpp:115-156`) | réponse `1` : Cyclops **lâche** sa cible, et le dit |
| **sortir du parc** | `TeenAstroSHC/Actions_Tel.cpp:124, 238` | `:hR#` | toujours `1` ; état de parc à l'EEPROM ; le suivi démarre si les moteurs sont actifs (`Command_h.cpp:63-67` ; `MountParkHomeController.cpp:213-223`) | rien : parquée, la monture n'avait plus de cible de Cyclops |
| **retournement** | `Actions_SyncGoto.cpp:47, 75-77` ; `LX200Client.cpp:762-775` | `:MF#` | en alt-az, rien, et aucune réponse (constat 28 du § 9) | rien ; le délai de la trame expire, et la séquence suivante commence par `:GXAS#` (§ 0, garde « réponse perdue ») |
| **sync en AD/Dec** : les mêmes menus, en mode Sync | `Actions_SyncGoto.cpp:31-85` ; `LX200Client.cpp:659-682` | `:SrL<ra>#`, `:SdL<dec>#`, `:CM#` | § 4.7 : le sync, qui démarre le suivi ; dans une séance `:AA#`, une étoile (H8) | **relayé** ; Cyclops garde sa cible et son décalage œil–tube, et relit |
| **sync en hauteur-azimut** | `Actions_SyncGoto.cpp:107-129, 451-465` ; `LX200Client.cpp:684-713` | `:Sz…#`, `:Sa…#`, `:CA#` | sync sur la cible en hauteur-azimut, sans démarrer le suivi (`Command_C.cpp:71-78`) | **relayé** ; Cyclops garde sa cible et son décalage œil–tube |
| **sync sur la cible utilisateur** | `Actions_SyncGoto.cpp:66-67` ; `LX200Client.cpp:715-723` | `:CU#` | la cible remplacée par celle de l'EEPROM, puis le sync, sans démarrer le suivi (`Command_C.cpp:60-70`) ; l'AD relue est quinze fois trop petite (constat 26 du § 9) | **relayé** ; Cyclops garde sa cible et son décalage œil–tube |
| **sync sur la maison** | `Actions_SyncGoto.cpp:69-70` (menu Sync) ; `LX200Client.cpp:608-620` | `:hF#` | refusé (`0`) en mouvement ; sinon la position devient la maison, les deux cibles 0/0, l'erreur effacée, le parc levé, le guidage interrompu, **le suivi arrêté**, « à la maison » (`Command_h.cpp:12-18` ; `MountParkHomeController.cpp:281-307`) | **relayé** ; Cyclops garde sa cible et son décalage œil–tube ; le suivi arrêté, [proposition 5] |
| **sync sur le parc** | `Actions_SyncGoto.cpp:72-73` (menu Sync) ; `LX200Client.cpp:624-636` | `:hO#` | refusé (`0`) sans parc enregistré ; sinon la position devient le parc, le suivi n'est pas touché (`Command_h.cpp:38-44` ; `MountParkHomeController.cpp:158-176`) | **relayé** ; Cyclops garde sa cible et son décalage œil–tube |
| **déplacements**, joystick sur les pages d'état | `SmartController.cpp:565-607` | `:Mn#`, `:Ms#`, `:Me#`, `:Mw#`, puis `:Qn#`, `:Qs#`, `:Qe#`, `:Qw#` au relâché | comme la voie (§ 13.1) | pendant une tenue, **recadre** : la position résolue au relâché, le guidage relu à 0, devient la cible tenue. Hors tenue, rien. La raquette coupée en plein mouvement, [proposition 10] |
| **vitesse des déplacements** | `Actions_Tel.cpp:19, 39, 43` | `:R<n>#` | comme la voie (§ 13.1) | rien |
| **arrêt d'un goto**, une touche pendant un goto | `SmartController.cpp:540-551` | `:Q#` | le goto en cours abandonné, ou les axes arrêtés (`Command_Q.cpp:9-19`) ; pendant l'attente d'arrivée, un arrêt laissé en attente (constat 27 du § 9) | un goto vers la cible de Cyclops arrêté, [proposition 7] |
| **spirale** | `Actions_SyncGoto.cpp:157-176` ; `LX200Client.cpp:784-789` | `:M@<n>#` | refusée (`0`) en goto ou en guidage ; sinon la monture tourne en spirale autour de sa position, « à la maison » effacé (`Command_M.cpp:288-301`) | réponse `1` : [proposition 8] |
| **suivi** : marche, arrêt, vitesses sidérale, lunaire, solaire, enregistrée | `Actions_Tel.cpp:340-373` ; `LX200Client.cpp:733-740` | `:Te#`, `:Td#`, `:TQ#`, `:TL#`, `:TS#`, `:TT#` | § 7, « arrêter le suivi », « changer la vitesse de suivi » ; `:Te#` ouvre la grâce de 10 s (`Command_T.cpp:59-76`) | **relayé** ; Cyclops garde sa cible et son décalage œil–tube ; le suivi arrêté par `:Td#`, [proposition 5]. **Pendant une tenue** : `:TQ#`, `:TS#`, `:TL#`, `:TT#` effacent ou remplacent son décalage de vitesse, et la tenue est suspendue, cible gardée, jusqu'à une action de l'utilisateur ou une nouvelle cible (dégradation, S75) ; `:Td#` la suspend aussi, son décalage de vitesse annulé (S73) |
| **séance `:AA#`** | `Actions_Tel.cpp:741, 759` ; `LX200Client.cpp:839` | `:AA#` | le modèle remis à zéro, EEPROM comprise, la monture resynchronisée sur la maison (cibles 0/0, suivi arrêté), une séance invisible ouverte (`Command_A.cpp:334-344`) | **relayé** ; les syncs du pointage suspendus (§ 0, garde « séance `:AA#` ») ; la cible de Cyclops, [proposition 6] |
| **autres séances, étoiles, abandon, enregistrement, effacement** | `Actions_Tel.cpp:535-820` ; `LX200Client.cpp:833-842` | `:A0#`, `:A0,m#`, `:A0,r4#`, `:A0,r6#`, `:A*#`, `:A*,m#`, `:A<k>#`, `:AB#`, `:AW#`, `:AC#`, `:AP#` | §§ 4.13 à 4.16 ; § 7, « aligner » | **relayé** ; aucun sync du pointage tant que la séance est relue (P8 de la dégradation) ; `:AB#` et `:AC#` terminent aussi une séance `:AA#` (§ 0) ; la cible de Cyclops, [proposition 6] |
| **côté de pilier** de la prochaine sync, puis la sync, puis l'annulation | `Actions_SyncGoto.cpp:134-155` ; `Actions_Tel.cpp:571-619, 683-731` | `:SmE#` ou `:SmW#`, puis un sync, puis `:SmN#` | la demande, consommée par le prochain sync de n'importe quel client (`Command_S.cpp:189-211` ; `Command_C.cpp:14-19`) | **relayé** ; [proposition 9] |
| **position utilisateur** enregistrée | `Actions_Tel.cpp:82, 186, 296` ; `LX200Client.cpp:1489` | `:SU#` | la position courante écrite à l'EEPROM, l'AD en heures (constat 26 du § 9) | **relayé** ; rien d'autre |
| **date, heure, fuseau, site**, et **le GNSS** | `TeenAstroSHC/Settings_TimeSite.cpp:15-65, 113-232` ; `LX200Client.cpp:343-352, 479-484, 1354-1395, 1492-1493` (les noms `syncTime` et `syncLocation` sont inversés) | `:SL…#`, `:SG…#`, `:SC…#`, `:W<n>#`, `:St…#`, `:Sg…#`, `:Se…#` ; `:gs#`, `:gt#` | § 7, « changer l'heure », « changer de site » : `:W…#`, `:St…#` et `:gs#` remettent le modèle à zéro, EEPROM comprise, et resynchronisent sur la maison | **relayé** ; heure et lieu relus et publiés de nouveau (H7) ; un modèle effacé fait prendre à OPM le chemin de la construction ; le suivi arrêté par une resynchronisation, [proposition 5] |
| **réglages** : limites, vitesses, moteurs, monture, codeurs, réfraction, parc et maison (`:hQ#`, `:hB#`, `:hb#`) | `TeenAstroSHC/Settings_*.cpp` ; `4_Firmware/indi_cyclops_teenastro/COVERAGE.md` au commit `8b1c9f1` pour la liste (le driver sorti du dépôt au #364) | `:SX…#`, `:S…#`, `:h…#`, `:E…#` | § 7 ; certains redémarrent la carte (`:SXME,…#`, `:SXEE,…#`, `:SXOI,…#`, `:S!n#`) ; `:hQ#` enregistre aussi le modèle (§ 4.16) | **relayé** ; relu (§ 0, garde « réglages ») ; une hypothèse rompue met le pointage en lecture seule (dégradation, S14 à S16) ; un redémarrage, la garde « redémarrage de la carte » ; la cible de Cyclops après un redémarrage, [proposition 12] |
| **push-to** | `Actions_SyncGoto.cpp:35-39, 80-83` ; `LX200Client.cpp:590-606` ; le menu push-to, un `:EMS#` par objet : `TeenAstroSHC/Actions_Tel.cpp:48-67` ; la page push-to : `SmartController.cpp:332-352`, `libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:268` ; `LX200Client.cpp:287, 1498-1499` | `:EMS#`, `:EMA#`, `:EMU#`, qui le commencent ; sur la page push-to, `:ED#` (l'écart), puis, au clic, `:ECS#` si l'utilisateur le confirme, et `:EMQ#`, qui le finit | `:EM[SAU]#` : le push-to (`PushtoStatus`, `Command_E.cpp:115-133`), qui rompt H6 (§ 4.4 ; octet 5 bit 2) ; la carte refuse alors les mouvements (§ 13.1, la ligne `move`). `:EMQ#` : `PushtoStatus` à `PT_OFF`, réponse `1`, sans garde (`:134-136`). `:ECS#` : en push-to, le tube et les codeurs synchronisés sur la cible ; hors du push-to, rien d'autre que `1#` (`:60-80`). `:ED#` : une lecture (`:87-110`) | **`:EMS#`, `:EMA#`, `:EMU#` déduisent leur règle de la part `user_motion` du droit** (`7_Docs/contrat-conduite.md` § 5.1) : refusées, répondues `5` sans partir, sous `mode_busy` (Mise en service, Caractérisation, Initialisation, bail de centrage compris) ; relayées sous `pass` (Repos, Service) et sous `push_to` (en Push-to : un objet de plus). **`:EMQ#` est relayé dans tous les modes**, comme l'arrêt : c'est ce qui défait. `:ECS#` et `:ED#` ne bougent pas le tube : relayés dans tous les modes. **La carte qui montre le push-to**, d'où qu'il vienne, met la conduite en Push-to (sa ligne 7a) : le pointage lâche sa cible et le dit (dégradation, S99), la session passe en lecture seule « H6 » (S16). **L'abandon du mode Push-to** est toujours accepté : la liaison finit d'abord le push-to par `:EMQ#` (la conduite, ligne 6 ; son § 12, E10) ; ce que `:EMQ#` fait des moteurs avec 0001 est à venir avec 0001 à ce contrat |
| **identification et lecture d'état** | `SmartController.cpp:101-113` ; `libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:197-210, 377-410` | `:GVP#`, `:GVN#`, `:GVD#`, `:GVB#`, `:GVb#` ; `:GXAS#` ; d'autres lectures (`:GX…#`, `:G…#`) | rien, sauf `:GXAS#`, qui fait avancer la phase d'alignement rapportée (§ 5.1) | **relayé** ; rien. La raquette identifiée ou non est un état du démon (dégradation, S58) |

*Remplace, ligne push-to, « `:EMS#`, `:EMA#`, `:EMU#` | le push-to, qui rompt H6 (§ 4.4 ; octet 5
bit 2) | **relayé** ; le pointage passe en lecture seule (dégradation, S16) ; la cible est gardée,
mais aucun recentrage ne part tant que le push-to est relu » : E9 est tranché, le push-to suit la
carte [A 2026-10-24, `plans/machine-etats.md` § 9 ; `7_Docs/contrat-conduite.md` § 12, E9].*

**Ce que la liaison en publie** (1c). Chaque geste classé est un événement numéroté
(`handset_gesture`, `7_Docs/contrat-socket-liaison.md` § 10.5), avec sa classe — `target`, `drop`,
`reframe`, `relayed`, `nothing`, les cinq issues de la colonne « Ce que fait le démon » — et ce que la
relecture qui le suit a établi (`readback`) ; l'état `handset` porte le dernier goto de la raquette
et ses déplacements en cours. La liaison publie ; ce que le pointage en fait vient aux points 3 et
5. Un goto en AD/Dec accepté, la cible relue [test `a_goto_of_the_handset_is_a_target_read_back`]
[banc `catalog_goto`] ; un goto en hauteur-azimut et le retour maison acceptés, lâcher [test
`a_goto_in_alt_az_and_home_let_go`] ; un déplacement relâché, recadrage au guidage relu à 0 [test
`a_move_released_is_a_reframe_once_the_guiding_is_read_at_zero`] [banc `manual_motion`] ; les
chemins et leurs trames [test `each_path_of_ct_13_2_has_its_gesture`]. Les lectures, les poses de
cible (`:Sr…`, `:Sd…`, `:Sz…`, `:Sa…`) et `:R<n>#` ne sont pas des gestes : la pose d'un goto ou
d'un sync se juge à la trame qui la suit.

**Le panneau.** Park et Go Home de la partie TeenAstro du panneau (`teenastro.do`, point 6) sont les
trames `:hP#` et `:hC#` de la voie : Cyclops lâche sa cible et le dit, comme pour la raquette
[arbitrage de l'architecte, 2026-10-17 ; étude E9, « Suite donnée »]. Leur table vient avec la
webapp (§ 13.1).

### 13.3 Les propositions à arbitrer

Les règles arbitrées le 2026-10-17 ne couvraient pas ces cas, ou le firmware les y rendait
dangereux. **Les treize propositions sont arbitrées par l'humain le 2026-10-17 : retenues telles
qu'écrites.** Elles font règle (§ 0, « Marques ») ; le titre de ce paragraphe reste, cité ailleurs.
La dégradation inventorie les situations qui les demandent, et dit qui tient chacune (son § 12).
Le « décalage » des propositions 1, 5 et 13 est le décalage œil–tube : la révision #154 l'écrit en
entier (§ 0, « Deux décalages, deux mots »), sans rien changer à la règle.

1. **L'origine de l'heure, et l'heure non établie** (H7). Une mise à l'heure **et** une mise à la date
   relayées, acceptées depuis le dernier démarrage de la carte, établissent l'heure comme « réglée à
   la main » : c'est le geste que la spec de l'atelier (H4) demande sans fix, et la liaison le voit
   passer. L'heure de la carte non établie est publiée quand même, marquée comme telle ; elle n'est
   pas propagée au Pi [décision de l'architecte, 2026-10-19, #310, qui remplace ici « propagée quand
   même au Pi, marquée comme telle, pour dater le journal » : l'heure et le lieu de la carte sont
   publiés, jamais propagés ; le journal est daté sur `CLOCK_BOOTTIME` ; l'horloge du Pi n'a qu'un
   propriétaire, chrony]. Ce qui dépend de l'heure (OPM, le sync, le goto
   de centrage, la sync du décalage œil–tube) reste refusé tant qu'elle n'est pas établie, par le pointage ;
   la liaison publie l'heure et son origine (H7) [tests `deg_s63_sans_fix_heure_non_etablie`,
   `entree_du_reglage_a_la_main_pour_1c`].
   *Arbitrée par l'humain, 2026-10-17.*
2. **La liaison qui redémarre sur une carte sortie de la maison** (H7). Les drapeaux GNSS y sont à 0,
   le bit 0 excepté, et ne disent rien. La liaison garde l'origine établie de l'heure dans un fichier
   volatil du Pi (sous `/run`, perdu quand le Pi s'éteint), avec l'heure de la carte à cet instant.
   À son redémarrage, sans redémarrage du Pi, l'origine reste établie si l'heure de la carte et
   l'horloge du Pi s'accordent encore à la seconde près, et si la carte n'est pas dans l'état d'un
   redémarrage (F4 de la dégradation). Sinon l'heure n'est pas établie, jusqu'à un retour à la maison
   ou au parc qui montre un fix, ou un réglage à la main [test
   `deg_s63_demon_redemarre_hors_de_la_maison`]. La même règle garde l'origine à travers une perte de
   session sans redémarrage de la liaison. La liaison compare les deux horloges, elle ne règle pas
   celle du Pi : la proposition tient tant que chrony garde l'horloge du Pi d'accord avec la carte
   [décision de l'architecte, 2026-10-21, #310].
   *Arbitrée par l'humain, 2026-10-17.*
3. **Un goto de la raquette pendant un goto** (§ 4.8). Toute réponse de la carte à `:MS#`, `:MA#` ou
   `:MU#` pendant un goto, refus compris, remet l'état de goto à « aucun » et laisse le goto en cours
   sans pilote ; le code `5` laisse en plus un arrêt qui stoppe le goto suivant (§ 4.8). Le goto en
   cours peut être celui du centrage de Cyclops, ou sa montée d'OPM. Le relais de la liaison relit
   `:GXAS#` avant de passer une de ces trois trames ; s'il montre un goto (octet 0 bit 1 ou octet 100
   bits 5-7), il ne l'envoie pas, et répond `5` à la raquette, la réponse même de la carte pour un goto
   déjà en cours, sans ses effets. Le driver de #82 refusait ces gotos à ses clients INDI
   (`4_Firmware/indi_cyclops_teenastro/README.md`, « Guards », au commit `8b1c9f1` ; le driver est
   sorti du dépôt au #364) ; son relais ne les arrêtait pas. *Remplace « refuse déjà » : le driver
   est supprimé [#364].*
   Tenue par le relais de la liaison [test `deg_s61_goto_raquette_pendant_un_goto_repond_5`].
   *Arbitrée par l'humain, 2026-10-17.*
4. **`pointing.stop` n'émet aucune trame** (§ 13.1). L'étude E8 (§ 4.2) suggérait que l'arrêt de la
   tenue « arrête la carte », par `:Q#`. Un `:Q#` pendant l'attente d'arrivée laisse un arrêt qui
   stoppe le goto suivant (constat 27 du § 9) [test
   `a_q_during_the_arrival_wait_leaves_a_stop_that_stops_the_next_goto`], et rien sur le fil ne
   sépare l'attente d'arrivée du goto lui-même. Le démon lâche sa cible et arrête sa séquence ; un goto lancé va à son terme,
   comme la montée d'OPM. Pour arrêter le tube, l'utilisateur a la raquette.
   *Arbitrée par l'humain, 2026-10-17.*
5. **Un suivi arrêté par la raquette pendant une tenue** : `:Td#`, et les trames qui resynchronisent
   la monture sur la maison et arrêtent le suivi en passant (`:hF#`, `:AA#`, `:AC#`, `:W…#`, `:St…#`,
   `:gs#`). La règle garde la cible ; mais la tenir demanderait un goto `:MS#` ou un sync `:CM#`, qui
   **redémarrent le suivi** (§§ 4.7, 4.8). Cyclops ne relance jamais un suivi qu'un autre a arrêté (la
   règle de P11 de la dégradation, étendue à la tenue) : il garde sa cible et son décalage œil–tube, suspend
   la tenue tant que le suivi relu est arrêté, et le dit ; la tenue reprend quand le suivi est
   relancé par l'utilisateur.
   *Arbitrée par l'humain, 2026-10-17.*
   *Complément, la tenue par décalage de vitesse* (#154) [arbitrage de l'architecte, 2026-10-17,
   E11-5] : la suspension annule le décalage de vitesse de Cyclops, que la carte garderait et
   appliquerait d'un coup quand le suivi redémarre (§ 4.9) ; la tenue repart de son anticipation
   quand le suivi est relu actif (dégradation, S73).
6. **Une séance d'alignement de la raquette** (`:AA#`, `:A0…#`, `:A*…#`) : ses gotos sont les siens,
   et aucun sync de Cyclops n'est permis tant qu'elle est ouverte (P8 de la dégradation ; H8), donc
   aucun recentrage. À son ouverture, Cyclops lâche sa cible et le dit (« raquette : alignement ») ;
   un goto de la raquette pendant la séance ne devient pas sa cible. La liaison le publie [test
   `proposition_06_a_handset_alignment_session_lets_go_and_its_gotos_are_not_targets`].
   *Arbitrée par l'humain, 2026-10-17.*
7. **Un goto vers la cible de Cyclops arrêté par la raquette** (`:Q#`) : que ce soit le goto de
   centrage de Cyclops ou le goto de la raquette qui a fait la cible, l'utilisateur a repris la main.
   Cyclops lâche sa cible, sans recentrer, et le dit ; il n'émet rien. La liaison publie un `:Q#`
   relayé sur un goto relu comme un lâcher [test `proposition_07_a_q_during_a_goto_lets_go`].
   *Arbitrée par l'humain, 2026-10-17.*
8. **La spirale de la raquette** (`:M@<n>#`) mène le tube autour de sa position, par la carte et non
   par la main : Cyclops lâche sa cible, et le dit [test `proposition_08_the_spiral_lets_go`].
   *Arbitrée par l'humain, 2026-10-17.*
9. **Une demande de côté de pilier relayée** (`:SmE#`, `:SmW#`, répondue `1`) : la liaison la voit,
   alors qu'elle est invisible dans `:GXAS#` (R4 de la dégradation). Le pointage suspend ses syncs
   jusqu'à ce qu'un sync relayé la consomme (`:CM#`, `:CA#` ou `:CU#` répondus `N/A#`, ou `:CS#`, qui
   ne répond rien) ou qu'un `:SmN#` relayé l'annule, comme pour une séance `:AA#`. La liaison la
   publie dans l'état (`handset.pier_side_request`) et par ses événements [test
   `proposition_09_a_pier_side_request_suspends_the_syncs`].
   *Arbitrée par l'humain, 2026-10-17.*
10. **La raquette coupée en plein déplacement.** Un `:M<d>#` relayé sans son `:Q<d>#` laisse l'axe
    avancer sans fin (§ 8). Quand la connexion de la raquette au relais se ferme sur un déplacement
    qu'elle a lancé et pas arrêté, la liaison envoie le `:Q<d>#` de cet axe, par la voie, comme le
    garde-fou de `move` (§ 13.1). Tenue par la liaison, par sa ligne `move stop` [test
    `deg_s59_raquette_coupee_en_deplacement`] [banc `handset_gone_in_a_move`].
    *Arbitrée par l'humain, 2026-10-17.*
11. **Un déplacement orphelin à l'ouverture.** Un démon arrêté en plein déplacement relayé, ou une
    ligne coupée avant le `:Q<d>#`, laisse l'axe avancer sans fin. À l'ouverture (au démarrage du
    démon et après toute perte de session, D5), un guidage « boutons » relu à deux lectures
    `‹période de reprise›` d'écart, alors que ni la voie ni le relais ne tiennent de déplacement, est
    arrêté par `:Qn#`, `:Qs#`, `:Qe#` et `:Qw#`, par la voie, et journalisé. Un client sur l'USB qui
    déplacerait la monture à ce moment serait arrêté aussi. Tenue par la liaison [test
    `deg_s62_deplacement_orphelin_a_l_ouverture`] [test
    `proposition_11_a_move_the_relay_holds_is_not_an_orphan`].
    *Arbitrée par l'humain, 2026-10-17.*
12. **La cible de Cyclops après un redémarrage de la carte**, quelle qu'en soit la cause. La carte
    revient à la maison ou parquée, suivi arrêté, cibles à 0/0 (§ 7). Tenir la cible demanderait un
    sync et un goto qui relanceraient le suivi (proposition 5). Cyclops lâche sa cible et le dit
    (« monture redémarrée »).
    *Arbitrée par l'humain, 2026-10-17.*
13. **Un déplacement de la voie pendant une procédure de Cyclops** (init, sync du décalage œil–tube). Un
    guidage relu pendant une séance d'OPM l'interrompt, et l'interruption efface le modèle
    (dégradation, S46). La voie refuse donc `move` pendant une procédure, avec le motif « procédure
    en cours », sauf à l'étape où la procédure attend un centrage de l'utilisateur. L'étude E9 (§ 3.3)
    laissait les mouvements permis pendant une procédure ; la raquette, elle, reste relayée, et S46
    s'applique à ses gestes.
    *Arbitrée par l'humain, 2026-10-17.*
