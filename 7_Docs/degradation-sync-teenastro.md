# Dégradation sur le fil : le sync et OPM avec TeenAstro 1.6.11 et 1.6.12

**Date** : 2026-10-12
**Dernière révision** : 2026-10-25
**Statut** : actif — inventaire des situations de dégradation du sync, d'OPM, de la liaison et de
la tenue de cible sur le port raquette, avec le comportement exigé de Cyclops ; la liaison (`4_Firmware/liaison/`, #142)
s'écrit et se teste contre lui, après le contrat, contre la fausse monture ; le § 12 dit qui tient
chaque situation
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-teenastro.md`,
`7_Docs/contrat-socket-liaison.md`, `CLAUDE.md`, `4_Firmware/fake-mount/README.md`,
`4_Firmware/fake-mount/tests/checklist.rs`, `4_Firmware/liaison/README.md`,
`4_Firmware/liaison/tests/degradation.rs`, `4_Firmware/liaison/tests/relay.rs`,
`7_Docs/contrat-superviseur.md`, `7_Docs/contrat-camera-solveur.md`, `7_Docs/contrat-conduite.md`
**Dérivé de** : `7_Docs/contrat-teenastro.md` (révision du 2026-10-17) ; code du firmware TeenAstro,
dépôt `https://github.com/charleslemaire0/TeenAstro`, branche `Release_1.6` : la carte principale aux
commits `efe66bd9cc2c692418b5557efcceeed80137e894` (version 1.6.11) et
`dbf2e369a547dfb0f01c22679fc95dddc1e78a20` (version 1.6.12), la raquette au premier, `efe66bd` ; le
firmware 1.6.12 compilé sur l'hôte, la fausse monture `4_Firmware/fake-mount/`, et ses tests ; le relais du
driver INDI de #82 (au commit `8b1c9f1` : le driver est sorti du dépôt au #364) ; pour la révision
du 2026-10-17, la spec de l'atelier (§ Dégradation, § Pointage, H4) et l'étude E9, tenues hors de ce
dépôt ; pour la révision #154, l'étude E11 de l'atelier (la
tenue continue par décalage de vitesse, son inventaire SG01 à SG37) et son § 11, les arbitrages de
l'architecte (K1, 2026-10-17), tenus hors de ce dépôt ; pour la révision #328, l'étude E12 de
l'atelier (le sync et le goto de centrage dans la liaison), ses arbitrages par l'architecte et les
réponses de l'humain (§§ 11 et 11.1, P3·0, 2026-10-18), et l'arbitrage de l'architecte du
2026-10-23 sur l'âge d'une résolution, tenus hors de ce dépôt ; `7_Docs/contrat-camera-solveur.md`
(§ 2.4, la date d'une trame) ; le crible de la fausse monture (`4_Firmware/fake-mount/README.md`,
« What a frame of Cyclops changed by one byte becomes », #189) ; pour la révision #341, la machine
à états de l'atelier (`plans/machine-etats.md`) et les décisions 1 et 2 de l'architecte du
2026-10-23, tenues hors de ce dépôt, et `7_Docs/contrat-conduite.md` ; pour la révision #344, ses
recoupements et les décisions de l'architecte du 2026-10-24 (`plans/machine-etats.md` §§ 8 et 9)

## 0. Lire ce document

Le contrat `7_Docs/contrat-teenastro.md` dit ce que Cyclops envoie et ce que la monture en fait. Il
ne fixe pas la politique de Cyclops quand les choses tournent mal (contrat § 6). Ce document la
fixe, pour le sync, pour OPM et pour la liaison du démon : **chaque situation où une hypothèse du contrat tombe sur le fil, ce
que Cyclops y détecte, ce qu'il fait, ce qu'il n'émet pas, et dans quel état il revient**. Il est
écrit avant le code, et le code s'écrit contre lui.

**Autorité.** Dans l'ordre : le firmware, par les tests de la fausse monture ; puis le contrat ; puis
ce document. **Ce document ne prime sur le contrat sur aucun point.** Il le complète là où le
contrat ne fixe pas de politique. Là où il le trouve en tort, ou incomplet, contre le firmware, il
le consigne au § 9, à reporter au contrat ; d'ici là, le firmware fait foi.

**Périmètre.**
- *Dedans* :
  - l'ouverture de session (contrat § 6.1, D5) et la relecture d'état ;
  - le sync qui préserve la cible d'un autre client (contrat § 6.2), ce qui le déclenche, et le sync
    correctif ;
  - OPM : le tronc et la montée de 45° (contrat § 6.5), la construction du modèle (§ 6.6), la
    première mise en service (§ 6.7), le recalage (§ 6.8) ;
  - les commandes qu'ils emploient : `:GVP#`, `:GVN#`, `:GXAS#`, `:Gtf#`, `:Ggf#`, `:GXrg#`, `:GXrt#`,
    `:GXEO#`, `:SrL`, `:SdL`, `:CM#` ; `:Sz`, `:Sa`, `:MA#` ; `:A0,r<n>#`, `:A<k>#`, `:AB#`, `:AW#` ;
    `:GXAn#`, `:GXAr#`, `:GXAf#` ;
  - **la liaison du démon** (contrat § 0) : ce qu'elle voit et ce qu'elle fait sur le fil quand la
    monture, la raquette portée, la voie de l'utilisateur, le démon lui-même ou le GNSS font défaut :
    ce que devient la cible de Cyclops, quelle séquence est abandonnée, ce qui est relu (§ 5.10).
    S'y ajoutent les trames du relais et de la voie (contrat § 13), et l'heure (contrat H7) ;
  - **l'étape du guidage** (révision #154) : la tenue continue de la cible par décalage de vitesse
    [décision de l'humain, 2026-10-17], qui remplace « recalage puis petit goto au-delà d'un
    seuil » ; le goto de centrage `:MS#` du grand écart (contrat §§ 4.8, 6.3), ses refus et le goto
    sur un goto ; le décalage de vitesse `:SXRr`/`:SXRd`, sa pose, sa relecture, son annulation, son
    bail et sa marque (contrat §§ 4.9, 4.10, 6.4) ; et ce qui en découle : Cyclops figé ou redémarré
    avec un décalage de vitesse appliqué, le décalage de vitesse effacé, remplacé ou écrêté, le ciel
    perdu, les gestes de la raquette et des autres clients pendant une tenue (§ 5.11).
- *Dehors* : la loi de la tenue elle-même (sa prédiction, son estimation, ses gains), qui n'est pas
  une dégradation (étude E11 §§ 2 et 3) : ce document n'en garde que les paramètres (§ 3.2) et ce
  qu'elle fait quand les choses tournent mal. La tenue d'une cible qui bouge sur le ciel n'est plus
  une question : la Lune relève du suivi brut de TeenAstro, une planète est tenue comme une
  position fixe [H, 2026-10-17] (§ 5.11, « Ce qui a été arbitré »).
- *Les gotos d'OPM* (la montée, les points de la répartition, l'étoile de la première mise en
  service) sont inventoriés ici quand ils passent par `:MA#`. Le contrat permet aussi `:MS#` pour
  certains d'entre eux (§§ 6.6, 6.7) ; par `:MS#`, ils partagent les refus et l'attente d'arrivée du
  goto de centrage, au § 5.11 (S70).

**Dans le périmètre du sync et d'OPM** (§§ 4 à 5.9), le pointage n'émet jamais `:MS#`, `:SXRr` ni
`:SXRd`, et les lignes du contrat § 2.6 qui les concernent n'y peuvent pas se produire ; aucun
décalage de vitesse de Cyclops n'y reste posé, la tenue l'annulant avant toute procédure (S98).
**Dans celui du guidage** (§ 5.11), le pointage demande `:MS#` pour le goto de centrage et
ceux d'OPM qui passent par lui ; la boucle, détentrice du décalage de vitesse, demande `:SXRr` et
`:SXRd` par les opérations du décalage de vitesse de la liaison (contrat § 6.4) ; leurs résidus de
trame (contrat § 2.6) y sont inventoriés (S79 à S82). La voie de l'utilisateur n'émet que sa table
(contrat § 13.1) ; le relais passe les trames de la raquette, `:MS#` compris (contrat § 13.2).
*Remplace « le pointage les demande : `:MS#` […], `:SXRr` et `:SXRd` par les opérations du décalage
de vitesse » : le décalage de vitesse appartient à la boucle [décision 1 de l'architecte,
2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7].*

**« Cyclops »**, dans ce document, est la liaison quand il s'agit du fil, et les autres processus du
démon quand il s'agit de sa cible (le pointage) ou de ce qu'il dit à l'utilisateur (le HAT, la
webapp) (contrat § 0 ; note d'architecture des processus de l'atelier). Les séquences du pointage
sont des opérations que la liaison exécute pour lui (contrat § 0, « La liaison du démon »). Les §§ 1 à 9 ont été écrits
pour le pointage : ils valent pour lui. Le § 5.10 dit ce que les deux autres sources de la liaison
y ajoutent, le § 5.11 ce que la tenue y ajoute. Le « décalage » de ce document est écrit en entier :
le décalage de vitesse (`:SXRr`, `:SXRd`) ou le décalage œil–tube (contrat § 0, « Deux décalages,
deux mots »).

**Conventions.** Ce sont celles du contrat § 0, sans exception :
- les citations `Fichier:ligne` renvoient au code du commit `dbf2e36` (1.6.12) ; hors des quatre
  fichiers qu'il change (contrat H1, « Ce que change 1.6.12 »), elles valent pour `efe66bd` (1.6.11),
  et celles de la raquette sont à `efe66bd`. Sans préfixe, le fichier est
  sous `TeenAstroMainUnit/` ; `libraries/…` et `TeenAstroASCOM_V7/…` sont relatifs à la racine du
  dépôt amont ;
- **[I]** marque une inférence, avec son motif ; **[carte n]** renvoie au point n du contrat § 10 ;
  **[essai Dn]** renvoie à un essai sur carte que ce document ajoute (§ 8) ;
- **[test `nom`]** : observé en faisant tourner le firmware du commit cité sur la fausse monture,
  et tenu par le test `nom` de ses suites (`4_Firmware/fake-mount/tests/`), comme au contrat § 0 ;
- **[proposition n]** renvoie à la proposition n du contrat § 13.3 : un comportement proposé pour un
  cas que les règles arbitrées ne couvraient pas, **arbitré par l'humain le 2026-10-17 et retenu tel
  qu'écrit** : il fait règle ;
- une valeur notée `‹…›` est un paramètre (§ 3.2) ;
- les hypothèses H1 à H10 sont celles du contrat § 1 ; D1 à D5 sont les règles d'échange du contrat
  § 2.5 ;
- « octet n » désigne l'octet n du paquet `:GXAS#` décodé (contrat § 5.3).

**Preuves.** Chaque comportement nomme le test de suite hôte qui le démontre contre la fausse
monture (`deg_…`), ou l'essai sur carte qui le tranchera. **Ceux de la liaison existent** (point 1b,
#142 ; et le relais, point 1c, #147) : `4_Firmware/liaison/tests/degradation.rs`, chacun du nom que ce
document lui donne, ou, quand ce nom suppose une séquence du pointage, d'un nom propre à 1c que le
§ 12 donne ; les gardes du relais et la ligne d'arrêt ont aussi les leurs,
`4_Firmware/liaison/tests/relay.rs`. **Ceux de l'opération du décalage de vitesse existent aussi**
(ticket K4, #163) : les `deg_s…` du § 5.11 que le § 12 donne à K4, dans
`4_Firmware/liaison/tests/degradation.rs`, avec `deg_r14_…` (§ 6). Les autres sont les noms que
porteront les tests de la voie (1d), des séquences du pointage (points 3 et 5) et de la tenue du
pointage, `tenue_s…`, jouée sur le banc hôte (ticket K7) ; ceux du point 3 sont rangés au § 12
par la brique qui les écrira, P3c à P3h (étude E12 §§ 7, 9 et 11), chacun dit « à venir » ; les faits du firmware qu'ils supposent
sont marqués [test `nom`] au contrat par le ticket qui les tient (K3, #161). Le § 12 dit, pour chaque situation, qui la tient. Un test renommé met ce
document à jour. Les faits du firmware que ces tests supposent sont déjà tenus, quand c'est le cas,
par un test de la fausse monture, cité [test `nom`].

## 1. Ce que Cyclops garantit pendant une dégradation

Ces quatre règles valent dans toutes les situations du § 5. Le § 6 dit où elles ne suffisent pas.

**G1 — Une action n'est tenue pour faite que relue.** Une cible posée, un sync, une restauration,
une étoile d'alignement ou un abandon de séance n'existent pour Cyclops qu'une fois un `:GXAS#`
valide, lu après l'écriture, qui les montre, avec `:GXAn#` pour une étoile. Une réponse d'un
caractère, ou son absence, ne suffit jamais à conclure. Deux écritures n'ont pas de relecture sur
le fil : la cible en hauteur-azimut, que seule l'arrivée du goto qui la vise montre (contrat
§ 4.11), et l'enregistrement `:AW#`, que seul le prochain démarrage de la carte montre (contrat
§ 4.16).

**G2 — Toute attente est bornée.** Chaque lecture a son délai. Chaque reprise a son nombre. Chaque
séquence a sa durée maximale, chaque goto la sienne, et l'attente d'un geste de l'utilisateur
aussi. Quand une borne tombe, Cyclops passe dans un état nommé (§ 3.1) au lieu d'attendre. Les
nouvelles tentatives d'ouverture se répètent à période fixe, et chacune est bornée.

**G3 — Aucun sync sans résolution valide.** Valide veut dire : acceptée par le solveur, avec assez
d'étoiles appariées, un champ cohérent avec l'objectif, et un âge d'au plus `‹âge max›` **au retour
de l'appel qui écrit `:CM#`**, pas au moment où la séquence commence. La pose doit aussi être
encadrée par des lectures qui montrent la monture immobile hors suivi (§ 4.2, P10). Une étoile
d'alignement suit la même règle, au retour de l'appel qui écrit `:A<k>#` (§ 4.7).
- **L'âge** est celui que définit le contrat caméra/solveur (`7_Docs/contrat-camera-solveur.md`
  § 2.4), le même pour tous ses usages, ici comme pour `‹âge max tenue›` : **compté depuis la fin de
  la pose au plus tôt**, `âge = maintenant − (end_ns − uncertainty_ns)`, sur `CLOCK_BOOTTIME`
  [arbitrage de l'architecte, 2026-10-18, sur la réponse de l'humain ; précisé le 2026-10-23].
  Pendant la pose, l'immobilité est vérifiée par P10 sur toute la fenêtre d'encadrement ; G3 borne
  ce qui suit : la résolution, la file, les étapes 0 à 4.
- **Qui le vérifie** [arbitrage de l'architecte, 2026-10-18, E12-3] : la liaison, avec la fenêtre de
  pose que le pointage lui passe, juste avant d'écrire `:CM#` et au retour de cette écriture
  (§ 4.3, étape 4) ; une résolution déjà trop vieille à la sortie de la file est refusée sans trame
  (`no_solve`). La validité de la résolution (acceptée, étoiles, champ) reste au pointage : la
  liaison ne connaît pas le solveur. Le pointage peut écarter avant une résolution trop vieille.

**G4 — Pas pire que si Cyclops était absent.** Ce que Cyclops laisse dans la monture après une
dégradation n'est jamais pire que ce qu'elle tiendrait sans lui. La seule exception est la liste
fermée des résidus du § 6, que le fil ne permet pas de fermer. « Pire » se juge sur : la cible d'un
autre client, la position que croit la monture, son suivi, ses réglages, son modèle d'alignement,
enregistré compris, et l'état des séances d'autres clients.
- **Ce que l'utilisateur demande n'est pas un résidu.** Sa demande couvre ce qu'il a demandé, et
  rien d'autre : la séquence initiale démarre un suivi arrêté (§ 4.3, les déclencheurs) ; une séance
  d'alignement, en s'ouvrant, efface le modèle enregistré, remet les deux cibles à 0/0 et démarre
  le suivi (contrat § 4.13), et une séance acceptée enregistre son modèle (contrat § 4.16).
- **Une séance qui échoue laisse la monture sans modèle** : c'est R9, un résidu voulu et assumé, dans
  la liste du § 6.

## 2. Les faits du fil sur lesquels l'inventaire s'appuie

Ces faits complètent le contrat. Le comportement du § 5 en dépend.

**F1 — Les trames de Cyclops sont exécutées dans l'ordre d'envoi.** Le canal `Serial1` n'a qu'un
tampon de trame. Tant qu'une trame est prête, la carte ne lit plus ce canal (`CommandSerial.cpp:29-30`),
et le tampon n'est vidé qu'à la prise de la trame (`CommandSerial.cpp:64-71`) [test
`point_01_a_ready_frame_holds_its_channel_and_frames_run_in_order`]. Conséquence : **une
réponse valide de `:GXAS#` décrit un état postérieur à l'exécution, ou au rejet, de toutes les trames
que Cyclops a écrites avant elle.** C'est ce qui rend D4 sûr : la relecture qui suit une écriture
sans réponse voit son effet, si elle en a eu un. [I] Cela suppose que le tampon de réception de
l'UART ne déborde pas [carte 2] ; avec D1, Cyclops n'a jamais plus d'une écriture et d'une lecture en
vol, soit au plus 29 octets.

**F2 — H3, H4 et l'activation des codeurs ne changent qu'à travers un redémarrage de la carte.** Le
type de monture et l'état des moteurs et des codeurs ne sont lus qu'au démarrage (`EEPROM.cpp:176-191,
457-467`, appelés depuis `Application.cpp:83`). Les commandes qui les changent demandent un
redémarrage, que le répartiteur exécute après la réponse (`Command_S.cpp:18-28` ;
`Command_SX.cpp:121-132, 531-543, 780-790` ; `Command.cpp:123-124`).

**F3 — Ce qui peut changer sans redémarrage et sans trace dans `:GXAS#`.**
- les drapeaux de réfraction `forGoto` et `forTracking` (`Command_SX.cpp:214-221`) ;
- le mode de recalage par codeurs (`Command_SX.cpp:139-151`) ; il ne compte que si les codeurs sont
  activés (`MountGotoSync.cpp:162`) ;
- l'ouverture d'une séance `:AA#` (`Command_A.cpp:334-344`) ;
- une demande de côté de pilier (`Command_S.cpp:189-211`) ;
- les hauteurs limites (`Command_S.cpp:143-158, 218-232`) ;
- la cible en hauteur-azimut (contrat § 4.11) ;
- le modèle enregistré à l'EEPROM (contrat § 4.16).

La réfraction, le mode de recalage et les hauteurs limites sont absents de `:GXAS#` [test
`point_11_refraction_encoder_mode_and_altitude_limits_are_not_in_gxas`]. Le reste de ce qui compte pour le sync et pour OPM est dans
`:GXAS#` : cible, position, suivi, goto, guidage, spirale, parc, maison, erreur, modèle, références,
phase d'alignement et numéro d'étoile, push-to, heure ; et le nombre d'étoiles est dans `:GXAn#`.

**F4 — L'état d'une carte qui vient de redémarrer.** Elle est parquée si un parc était enregistré et
actif, sinon à la maison (`Application.cpp:115-122` ; `MountParkHomeController.cpp:178-210, 281-306`).
Le suivi est arrêté, la cible vaut 0/0, aucun goto, aucun guidage, aucune spirale, aucune séance
`:AA#` ni par étoiles, aucune demande de côté (`Mount.cpp:50-80` ; `MountParkHomeController.cpp:286-289,
303` ; `EEPROM.cpp:294`). Le modèle d'alignement est rechargé de l'EEPROM s'il y a été enregistré :
l'octet 1 bit 3 peut donc valoir 1 (`EEPROM.cpp:268, 305-327, 446-449`), sans son nombre d'étoiles,
son RMS ni ses termes (contrat § 4.17). La réfraction, le recalage et le lieu reviennent de l'EEPROM
(`EEPROM.cpp:260-265`). **La ligne se tait** : la carte garde `Serial1` fermé 3,46 s depuis la mise
sous tension, plus 1 s pour un redémarrage commandé (`Application.cpp:33-37, 69-75, 128, 141, 160` ;
`TeenAstroMainUnit.cpp:38`) [test `point_05_a_restart_silences_the_line_then_returns_the_reboot_state`].
Le démarrage du cœur Teensyduino, absent du dépôt, s'y ajoute [carte 6]. Pendant les 10 s qui
suivent la mise sous tension, la sécurité n'arrête pas non plus le suivi (`Mount.cpp:75` ;
`Application.cpp:206-213`).

**F5 — L'heure de la carte peut sauter.** Un autre client la réécrit par `:SL…#`, `:SC…#`
(`Command_S.cpp:62-74, 160-172`) ou `:SXT0`, `:SXT1`, `:SXT2` (`Command_SX.cpp:483-524`). Le pilote
ASCOM du dépôt le fait à sa connexion si l'écart dépasse 2 s
(`TeenAstroASCOM_V7/TeenAstroASCOM_V7/TelescopeDriver/TelescopeHardware.cs:597-600`). La carte le fait
aussi seule, une fois après son démarrage, dès que son GNSS est valide, **si elle est à la maison**
(`Command_GNSS.cpp:33, 40-55`) [test
`point_12_a_gnss_fix_sets_the_clock_once_at_home_and_its_flags_fall_away_from_home`]. L'AD rapportée suit le temps sidéral (`Command_GX.cpp:172-173`) : elle
saute avec l'heure, alors que la hauteur et l'azimut ne bougent pas [test
`point_10_sidereal_time_in_hundredths_drives_the_reported_ra_and_can_jump`].

**F6 — Le `#` de l'ouverture fait répondre ce qu'il exécute.** Si le tampon de la carte contient un
début de trame, le `#` seul de D5 l'exécute (contrat § 2.6), et la réponse part sur `Serial1`
(`Command.cpp:115-118`) [test `point_02_a_lone_hash_runs_the_residue_and_answers_on_its_channel`].
Avec les trames du périmètre, ce que Cyclops reçoit après son `#` dit ceci (contrat §§ 2.6, 3) :
- `N/A#` : un `:CM` accepté (`Command_C.cpp:53-56`) ;
- `1` : une pose acceptée, `:SrL`, `:SdL`, `:Sz` ou `:Sa` (`Command_S.cpp:35-36, 105, 258, 338-339`) ;
  une commande d'alignement, `:A0,r<n>`, `:A0`, `:A<k>`, `:AB` ou `:AW` (`Command_A.cpp:176, 311,
  355, 360`) ; un `:MA` ou un `:MS` refusé avec le code 1 (`Command_M.cpp:74-75, 221-222`) ; et,
  dans le périmètre du guidage (§ 5.11), un `:SXRr` ou un `:SXRd` (`Command_SX.cpp:293, 317`) ;
- `0` : une pose refusée, ce que seule une valeur tronquée de `:Sz` ou `:Sa` produit (contrat § 2.6) ;
  un `:SXRd` refusé, compensation sur un axe, hors alt-az (H3 ; `Command_SX.cpp:321`) ; ou un `:MA` ou un
  `:MS` accepté, donc **un goto lancé** ;
- un autre caractère, de `2` à `?` : un `:MA` ou un `:MS` refusé, avec son code (contrat § 4.8) ;
- une valeur terminée par `#` : une lecture tronquée ;
- rien : un `:CM` refusé, une forme d'alignement refusée (`:A0,`, `:A0,r`, `:A3` hors d'une séance par
  étoiles), un début sans commande.

La réponse seule ne dit donc pas toujours quelle trame a été exécutée : `:GXAS#` et `:GXAn#`, lus
ensuite, et la marque de séance (§ 4.7), le disent (S10).

**F7 — « À la maison » et suivi actif s'excluent ; la maison reste possible en session.** La carte
efface « à la maison » dès que le suivi tourne (`MountQueriesTracking.cpp:274-275, 459`) [test
`point_08_the_spiral_flag_and_home_cleared_by_tracking`], et à tout sync ou goto
(`MountGotoSync.cpp:111, 418`) [test `cm_on_a_stopped_mount_starts_tracking_and_leaves_home`].
- **Suivi arrêté, la monture peut être à la maison** : au démarrage de la carte (F4), après une
  remise à la maison par un autre client (S18, S26), ou par la sécurité (F9). Depuis le retrait de
  P6 (§ 4.2), une séquence initiale peut partir de là.
- **Avec la maison viennent** la mise à l'heure GNSS de la carte, une fois après son démarrage
  (F5), et les changements de lieu par `:St`/`:Sg`, qui ne passent qu'à la maison ou parqué
  (`Command_S.cpp:113, 266` ; `Command_GNSS.cpp:33, 42`). `:St` remet aussi le modèle à zéro, EEPROM
  comprise, et resynchronise sur la maison (contrat § 7).
- **Le premier mouvement de Cyclops en sort.** Dans OPM, la montée (`:MA#`) efface « à la maison »
  avant tout sync (contrat §§ 4.7, 4.12). Dès lors, la carte cesse de lire le GNSS : sa mise à l'heure,
  si elle n'avait pas encore eu lieu, n'aura plus lieu avant un retour à la maison (contrat § 4.7).

**F8 — Un sync démarre un suivi arrêté ; ce démarrage seul ouvre une grâce de 10 s.** `:CM#` démarre
le suivi s'il était arrêté (`Command_C.cpp:57` ; `MountQueriesTracking.cpp:452-461`). La grâce est
ouverte dans ce démarrage, et seulement là (`MountQueriesTracking.cpp:458` ; `Application.cpp:38,
206-213`) : **si le suivi tournait déjà, le sync n'ouvre aucune grâce** [test
`f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking`]. Ce que fait ensuite la sécurité
sur une position hors limites :

| Suivi au moment du sync | Limite d'axe | Hauteur minimale ou maximale |
|---|---|---|
| **arrêté** : le sync le démarre, grâce ouverte | l'erreur (octet 4 = 4 ou 5) est levée **tout de suite**, au tour de boucle qui suit le sync ; seul l'arrêt du suivi attend la fin de la grâce [test `s36_an_axis_limit_raises_its_error_even_during_the_grace`] | **l'erreur (2) et l'arrêt attendent tous deux** la fin de la grâce [test `f8_from_a_stopped_tracking_the_altitude_check_waits_10_s`] |
| **actif** : pas de grâce | l'erreur et l'arrêt au tour de boucle qui suit le sync (`MountQueriesTracking.cpp:276-293`) | l'erreur (2) et l'arrêt en environ 0,25 s [test `f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking`] |

- **Les délais.** Les contrôles d'axe tournent à chaque tour de boucle (`MountQueriesTracking.cpp:269-293`,
  appelé depuis `Application.cpp:216-229`). Le contrôle de hauteur tourne au centième de seconde
  sidérale, sur une hauteur rafraîchie toutes les 0,2 s sidérale (`MountQueriesTracking.cpp:361-362,
  386-398`) : un arrêt pour la hauteur vient jusqu'à environ 0,25 s après sa cause, pas au tour de
  boucle suivant.
- **L'erreur ne reste pas.** Elle retombe à 0 d'elle-même quand la position revient dans ses limites
  (`MountQueriesTracking.cpp:283-284, 292-293, 397-398`) ; le suivi, lui, reste arrêté.
- **D'autres démarrages ouvrent la même grâce**, par la même fonction : `:A0,r<n>#` (contrat § 4.13 ;
  `Command_A.cpp:169`) et un `:MS#` accepté (`Command_M.cpp:219`). Un `:Te#` d'un autre client
  l'ouvre même sur un suivi qui tourne déjà : il réarme la grâce avant de démarrer le suivi
  (`Command_T.cpp:59-66`).

**F9 — À la maison ou parquée, toute erreur fait resynchroniser la monture sur la maison.** Le
contrôle de sécurité, à chaque tour de boucle, resynchronise sur la maison une monture à la maison
qui porte une erreur, et lève le parc d'une monture parquée qui en porte une, pour la
resynchroniser de même (`MountQueriesTracking.cpp:327-336`). Avant, il efface de l'EEPROM la maison
enregistrée, ou le parc enregistré (`MountParkHomeController.cpp:52-59, 245-249`) : le contrat le
dit depuis sa révision du 2026-10-17 (H10, « La règle générale »). La synchronisation sur la maison
remet les deux cibles à 0/0, efface l'erreur et arrête le suivi (`MountParkHomeController.cpp:281-306`).
- C'est H10 pour une maison sous l'altitude minimale : une cible posée là ne dure pas [test
  `a_target_posed_at_home_below_the_minimum_altitude_is_wiped`], et la cible en hauteur-azimut de la
  montée non plus [test `h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused`]. L'erreur
  levée est effacée dans le même tour : l'octet 4 la montre rarement [I : il faudrait que le paquet
  soit calculé entre le contrôle et la resynchronisation, qui se suivent dans le même appel].
- [I] **Une position de parc sous l'altitude minimale est perdue** : 10 s après la mise sous tension
  (F4), le contrôle de hauteur lève son erreur, le parc est levé et la monture se croit à la
  maison, alors que le tube est resté au parc, et le parc n'est plus enregistré (contrat H10 ; § 9,
  point 11, reporté).

**F10 — Le relais n'envoie que des trames entières, entre deux séquences.** Il assemble une trame de
la raquette de `:` à `#` et ne l'envoie qu'à son `#` ; un client qui se coupe en pleine trame n'en
laisse rien sur le fil ; une séquence de la liaison tient le fil de sa première trame à sa dernière
(contrat § 0, garde « sérialisation » ; `4_Firmware/indi_cyclops_teenastro/src/relay.cpp:128-171` et
`wire.h:186-198` au commit `8b1c9f1`, le relais de #82, sorti du dépôt au #364 ; dans la liaison,
`4_Firmware/liaison/src/relay.rs`, l'assemblage de la trame). *Remplace
« `4_Firmware/indi_cyclops_teenastro/src/relay.cpp:128-171` ; `wire.h:186-198` » : le code du driver
n'est plus dans l'arbre [#364].* Conséquence : **une trame de la raquette ou de la voie ne tombe jamais au milieu
d'une séquence de Cyclops** ; elle tombe entre deux, et c'est la séquence suivante qui la voit
(F1). Elle attend au plus la durée de la séquence, sous les 4 000 ms de la raquette portée (contrat
§ 0) ; au-delà de quatre attentes perdues, la raquette redémarre (S59).

**F11 — Un déplacement à la main n'a pas de fin, et la carte ignore en silence ce qu'elle refuse.**
`:Mn#`, `:Ms#`, `:Me#`, `:Mw#` lancent un axe sans durée, jusqu'au `:Q<d>#` ; ni eux, ni `:Q<d>#`,
ni `:R<n>#`, ni `:Q#` ne répondent ; refusés (parqué, en goto, moteurs coupés, un autre guidage),
ils ne font rien (contrat § 13.1 ; `MountMove.cpp:40-75` ; `Command_R.cpp:35`). Seule la relecture
de l'octet 3 bits 5-7 et de l'octet 1 bits 0-2 dit ce qu'ils ont fait.

**F12 — Un `:Q#` pendant l'attente d'arrivée laisse un arrêt en attente**, qui stoppe le goto
suivant dès son départ (contrat § 9, constat 27) [test
`a_q_during_the_arrival_wait_leaves_a_stop_that_stops_the_next_goto`]. Cela vaut pour le `:Q#` de
la raquette, et c'est pourquoi la voie n'en émet jamais sur un goto relu (contrat § 13.1).

## 3. Les états de la session et les paramètres

*Remplace le titre qui disait ces états ceux « de Cyclops » : ce sont les états de la session, que
tient la liaison ; les modes de Cyclops sont ceux de la conduite (`7_Docs/contrat-conduite.md` § 1)
[`plans/machine-etats.md` § 8].*

### 3.1 Les états de la session

Les situations du § 5 disent dans lequel de ces états la session revient. **Ce sont les états de la
session, pas les modes de Cyclops.** La liaison les tient (« Qui tient ces états », ci-dessous) ; le
mode — Repos, Mise en service, Caractérisation, Initialisation, Service, Push-to — est l'intention
de Cyclops, que tient la conduite (`7_Docs/contrat-conduite.md` § 1). Les deux sont vrais en même
temps : Prêt est un état de la session dans tous les modes, et Lecture seule suspend le mode qui
commande, sans le changer — Repos et Push-to ne sont jamais suspendus (contrat de la conduite § 6) ;
la Lecture seule d'un push-to relu ne suspend rien : elle met en Push-to (« Le push-to »,
ci-dessous).
La première mise en service d'OPM (§ 4.7) est une procédure du pointage, jouée en Initialisation :
ce n'est pas le mode Mise en service.
*Remplace « Repos et Push-to ne sont jamais suspendus (contrat de la conduite § 6). » seul : E9 est
tranché [A 2026-10-24, `plans/machine-etats.md` § 9].*
*Remplace « Les situations du § 5 disent dans lequel de ces états Cyclops revient » : ces états sont
ceux de la session, et un mode de la conduite n'en est pas un.*

| État | Ce que Cyclops émet | Ce qui l'en fait sortir |
|---|---|---|
| **Hors session** | rien d'autre que l'ouverture (§ 4.1), une fois toutes les `‹période de reprise›` | une ouverture réussie |
| **Lecture seule** (avec son motif) | les seules lectures du jeu fermé ; aucune écriture, sauf la restauration d'une cible que Cyclops vient de remplacer (§ 4.3, étapes 6 et 7), l'abandon de sa propre séance (§ 4.7) et, à l'abandon du mode Push-to, la fin du push-to (`:EMQ#`, contrat de la conduite, ligne 6 ; son § 12, E10) | la levée du motif, constatée par relecture (§ 5) ; une perte de session |
| **Prêt** | des lectures ; **une séquence initiale** (§ 4.3), sur une demande de l'utilisateur, quand une résolution valide et les préconditions sont là ; **un sync correctif** (§ 4.5), quand une situation du § 5 le demande et que P11 tient ; **OPM** (§§ 4.6 à 4.8), sur une demande de l'utilisateur | une séquence, une montée ou une séance ; un motif de lecture seule ; une perte de session |
| **En séquence** | les trames du § 4.3 ou de la montée (§ 4.6), dans l'ordre | la fin de la séquence ou de la montée, réussie ou abandonnée ; une perte de session |
| **En séance** | les trames de la séance d'alignement (§ 4.7), dans l'ordre ; la marque de séance est posée sur le Pi | l'enregistrement ou l'abandon, et la marque effacée ; une perte de session (reprise, § 4.7) |
| **Réconciliation** (D4) | `:GXAS#` seulement, après `‹silence›` | un `:GXAS#` valide (retour à l'étape interrompue) ; `‹N échecs›` échanges ratés de suite (Hors session) |

*Remplace, ligne Lecture seule, « et l'abandon de sa propre séance (§ 4.7) » seul : l'abandon de
Push-to finit le push-to par `:EMQ#` [A 2026-10-24, `plans/machine-etats.md` § 9, E9].*

Une **perte de session** est le passage en Hors session après `‹N échecs›` échanges ratés de suite,
qu'ils soient muets, invalides ou pollués. Elle efface tout ce que Cyclops savait de la monture,
sauf ce qu'il faut pour la reprise d'une séquence (§ 4.4) ou d'une séance (§ 4.7).

**Qui tient ces états** [arbitrage de l'architecte, 2026-10-18, E12-1]. La séquence du sync, et
**toute garde qui porte sur l'état de la monture**, même celles qui durent au-delà d'une opération,
sont à la liaison : un pointage relancé repart sans mémoire, et une garde qu'il tiendrait se
perdrait avec lui (après un côté de pilier consommé, il synchroniserait du mauvais côté, S28). **La
Lecture seule est donc, pour le pointage, la projection de ce que la liaison publie et refuse** ; le
pointage ne la tient pas, il la lit (`7_Docs/contrat-socket-liaison.md` §§ 3.1, 4.6) :

| Motif de Lecture seule | Ce que la liaison en publie | Ce qu'elle refuse, sans écrire |
|---|---|---|
| H4, H5, H6 (S14 à S16) | les hypothèses (`hypotheses`) | `hypothesis_broken` |
| « séance d'alignement » (5a, P8 ; S19, S27) | les syncs suspendus, cause `aa_session` ; l'octet 99 et la phase relus | `session_open` (P8, à l'étape 1) ; `handset_session` pour une séance relayée |
| « côté de pilier » (5b ; S28) | les syncs suspendus, cause `pier_side`, jusqu'au retour de l'octet 0 bit 7 à sa valeur d'avant le sync, ou à une ouverture | `pier_side` |
| « échecs répétés » (S05, S13, S37) | les syncs suspendus, cause `repeated_failures`, pendant `‹pause›` ; le compte des séquences ratées de suite | `repeated_failures` |
| « séance interrompue », « séance non abandonnée » (§ 4.7) | — : point 5 | — : point 5 |

Ce que le pointage garde : quand et sur quoi synchroniser, et ce qu'il dit à l'utilisateur (§ 4.3,
« Qui fait quoi ») ; « recalage à refaire », « monture sans modèle » et « heure non établie »,
ci-dessus, sont ses signaux.

**Ce que Cyclops signale à l'utilisateur.** Trois signaux durent au-delà d'une situation, et Cyclops
les garde, quel que soit l'état de la session :
- **« recalage à refaire »** : un sync correctif était demandé et n'a pas eu lieu (P11, § 4.5), ou un
  sync a été déclassé sans correction possible. Il tombe à la prochaine séquence initiale faite ;
- **« monture sans modèle »** : une séance de Cyclops s'est finie sans enregistrement (R9). Il tombe
  au prochain enregistrement, ou quand une relecture montre un modèle valide ;
- **« heure non établie »** : ni le GNSS ni un réglage à la main n'ont donné l'heure (contrat H7 ;
  S63). Il tombe quand l'heure est établie.

*Remplace « Deux signaux durent […] quel que soit son état » : la liste en compte trois, et l'état
est celui de la session.*

**Les deux autres sources de la liaison, dans ces états** (contrat § 0). Ces états sont ceux de la
session, que la liaison tient. Dans chacun, dès que la ligne est ouverte (contrat
§ 0, « Une hypothèse fausse »), le relais passe les lectures et les trames de la raquette qui ne
bougent pas le tube ; celles qui le bougent suivent le droit de commande, mode par mode
(`7_Docs/contrat-conduite.md` §§ 5 et 5.1 ; `7_Docs/contrat-socket-liaison.md` § 4.8), et l'arrêt
passe toujours ; une trame qui arrive pendant une séquence attend sa fin (F10). La
voie de l'utilisateur émet sa table en Prêt et en Lecture seule, sauf sous H1 fausse ; elle se tait
Hors session et en Réconciliation, et refuse ses actions avec le motif de l'interface
(`mount_searching`, `mount_mute`, `mount_unexpected_version`, étude E9 § 5.4) ; En séquence et En
séance, ses trames attendent la fin de la séquence, et `move` suit la [proposition 13] du contrat ;
ses trames qui bougent le tube suivent le même droit.
*Remplace « Dans chacun, le relais passe les trames de la raquette dès que la ligne est ouverte » :
le relais et la voie suivent le droit de commande ; les lectures et les trames qui ne bougent pas le
tube passent dans tous les modes, celles qui le bougent suivent la table des transitions, l'arrêt
passe toujours [décision 2 de l'architecte, 2026-10-23, #341]. Remplace aussi « Ces états sont ceux
de la séquence du pointage » : ce sont ceux de la session.*

**La tenue, dans ces états** (§ 5.11). La tenue de la cible a ses **phases**, que le pointage
publie avec sa cible (étude E9 § 5.2) ; ce document les emploie ainsi :
- `none` : aucune cible ;
- `goto` : un goto relu en cours, l'acquisition d'une cible nouvelle ou un goto de la raquette ;
- `recentering` : le grand écart, l'annulation du décalage de vitesse, le sync qui préserve la cible
  et le goto de centrage (§ 5.11, « Le grand écart ») ;
- `holding` : la tenue continue, un décalage de vitesse posé à chaque résolution valide ;
- `blind` : **la tenue à l'aveugle** — le ciel perdu depuis `‹aveugle max›`, la contre-réaction
  coupée, l'anticipation d'une fiche valide posée par la boucle, avec le motif du solveur
  (`no_solve`, `camera_absent`) ; elle dure tant que la fiche vaut pour la monture qui tourne, sans
  délai qui l'arrête (S89). Tout abonné sait ainsi qu'on tient sans ciel. Nouvelle [H 2026-10-24 :
  « sans ciel, on continue sur le modèle et l'anticipation » ; `plans/survie.md` § 5.1, dans
  l'atelier] ; le nom est proposé ici, et s'écrit avec la phase dans le contrat du pointage ;
- `suspended` : la cible gardée, la tenue arrêtée, **avec son motif** — le ciel perdu n'est plus le
  seul (étude E9 § 5.2 ne connaissait que lui) : `no_solve`, `camera_absent`, `mount_mute`,
  `external_guiding`, `mount_busy`, `below_horizon`, `out_of_range`, et les motifs
  nouveaux de la tenue (§ 5.11), dont `unexplained_shift` (« choc détecté ») : un écart que rien
  n'explique, Cyclops relocalisé sans bouger, **la reprise attendue de l'utilisateur** (S90,
  « L'écart inexpliqué ») [H 2026-10-24 ; `plans/survie.md` § 5.4] ;
- `released` : la cible lâchée, et dite ; un push-to relu la lâche, motif `push_to` (S99).
*Remplace « `external_guiding`, `push_to`, `mount_busy` » et « `released` : la cible lâchée, et
dite » seul : un push-to relu lâche la cible, il ne la garde plus [A 2026-10-24,
`plans/machine-etats.md` § 9, E9].*

La tenue vit dans l'état Prêt : chaque pose du décalage de vitesse est une opération courte de la
liaison, que **la boucle** demande, détentrice de la part `rate_offset` du droit de commande en
Service (`7_Docs/contrat-socket-liaison.md` §§ 4.5, 4.8) ; le grand écart est une séquence (§ 4.3),
que le pointage demande, la boucle suspendue et son décalage annulé avant elle. Hors session et en
Réconciliation, la tenue n'émet rien ; en Lecture seule, rien d'autre que l'annulation du décalage de
vitesse de la boucle, que le contrat permet sous une hypothèse fausse (contrat § 6.1).
*Remplace « chaque pose de son décalage de vitesse est une opération courte de la liaison » et
« l'annulation de son propre décalage de vitesse » : le décalage de vitesse appartient à la boucle,
plus au pointage ; pendant un recentrage, la boucle est suspendue et son décalage annulé avant la
séquence [décision 1 de l'architecte, 2026-10-23, #341 ; `plans/architecture-fonctionnelle.md` § 4].*

**Le push-to, un seul fait vu de trois machines** [`plans/machine-etats.md` §§ 8 et 9]. Le push-to
de la carte, relu à l'octet 5 bit 2 (P5), est un seul fait. Trois machines le voient, chacune à sa
façon, et leurs trois états sont vrais en même temps ; chacune dit sa sortie :
- **la session** (S16) : H6 tombe, la session passe en Lecture seule, motif « H6 » ; la liaison
  n'y écrit que ce que le contrat permet sous une hypothèse fausse (contrat § 6.1), et, à l'abandon
  du mode Push-to, la fin du push-to (`:EMQ#`, ci-dessus). Elle en sort, vers Prêt, à la relecture
  qui montre l'octet 5 bit 2 à 0 ;
- **la conduite** : **un push-to relu met la conduite en Push-to**, d'où qu'il vienne — la raquette,
  un autre client de la carte, un reste (`7_Docs/contrat-conduite.md` § 5, ligne 7a) ; le mode en
  cours finit comme son abandon, et n'est jamais suspendu : à la reprise, le tube repartirait contre
  le geste de l'utilisateur. Personne ne détient `mount` ni `rate_offset` : un sync ou une pose y est
  refusé `no_command_right` dès son arrivée (`7_Docs/contrat-socket-liaison.md` § 4.8), une cible
  refusée `push_to`. Le mode dure tant que la carte montre le push-to ; il en sort vers Repos quand
  elle ne le montre plus (ligne 7b), par l'abandon de l'utilisateur, la liaison finissant d'abord le
  push-to par `:EMQ#` (ligne 6), ou par la relance de la conduite (ligne 16) ;
- **la tenue** (S99) : **la cible lâchée**, `released`, motif `push_to` : en quittant Service pour
  Push-to, le pointage lâche sa cible et le dit. En Push-to puis en Repos, personne ne détient
  `rate_offset`, et la tenue ne repose rien ; elle ne repart que sur une cible nouvelle, en Service
  (ligne 4 de la table de la conduite), par sa phase `goto`.

**Un push-to n'est ni une hypothèse rompue ni une panne** : ce que l'utilisateur voit est le mode
Push-to, et le motif `push_to` (« Push-to ») des trames refusées et de la cible lâchée. La Lecture
seule « H6 » de la session est l'effet attendu du push-to, pas un signal à l'utilisateur : elle
n'est pas parmi les trois ci-dessus, et ne suspend aucun mode (contrat de la conduite § 6).
`hypothesis_broken` reste pour H6 tombée autrement, par `:SXEO`, que l'octet 5 ne montre pas.

*Remplace le bloc qui disait la conduite en Push-to « quand l'utilisateur l'a choisi », sortant
« que par l'utilisateur, vers Repos (sa table, ligne 6), ou par la relance de la conduite » ; la
tenue « `suspended`, motif `push_to`, la cible gardée » ; et « Ce qui n'est pas écrit : un push-to
relu hors du mode Push-to […], que le contrat de la conduite suspend aujourd'hui par
`hypothesis_broken`, et ce que la tenue fait alors de sa cible gardée […] : écart E9 » : E9 est
tranché, le push-to suit la carte [A 2026-10-24, `plans/machine-etats.md` § 9].*

### 3.2 Les paramètres

Les valeurs de départ servent aux suites hôte et aux premiers essais. La mesure sur carte les fixe.

| Paramètre | Ce qu'il borne | Départ | Fixé par |
|---|---|---|---|
| `‹silence›` | durée sans octet reçu avant chaque envoi (D1) | 10 ms | [carte 1] |
| `‹délai(c)›` | attente de la réponse de la commande c ; pour une réponse terminée par `#`, le délai repart à chaque octet (contrat D3) | 30 ms ; 80 ms pour `:GXAS#` ; 2 s pour `:A<n>#`, qui répond après l'ajustement, et pour `:AW#`, qui écrit l'EEPROM | [carte 1] ; [carte 13] pour `:A<n>#` ; [carte 14] pour `:AW#` |
| `‹délai max›` | attente après le `#` seul de l'ouverture : le plus long des `‹délai(c)›` | 2 s | [carte 1], [carte 13], [carte 14] |
| `‹N échecs›` | échanges ratés de suite avant la perte de session | 3 | [carte 1] |
| `‹période de reprise›` | intervalle entre deux ouvertures, entre deux relectures d'un motif de lecture seule, et entre deux tentatives d'une annulation de l'ouverture due (contrat § 6.4 ; S85, S86, S88) | 1 s | — |
| `‹fraîcheur›` | âge maximal, sur l'horloge monotone de Cyclops, de la lecture sur laquelle une écriture se fonde, mesuré au retour de l'appel d'écriture | 150 ms | [carte 1] |
| `‹durée max séquence›` | durée de l'étape 0 à la fin de l'étape 8 | 2 s | [carte 1] |
| `‹âge max›` | âge d'une résolution (G3 : depuis la fin de la pose au plus tôt, `7_Docs/contrat-camera-solveur.md` § 2.4), au retour de l'écriture de `:CM#` ou de `:A<k>#` ; vérifié par la liaison (G3) | 2 s | la mesure d'E-2 (la latence de la trame à la solution, [E-2 M3]) plus la séquence (≈ 350 ms, § 4.2) |
| `‹tolérance cible›` | écart entre une cible relue et la valeur écrite (contrat § 4.5) | 1e-7° | [carte 12] |
| `‹tolérance sync›` | écart entre la position relue et P après un sync (contrat § 4.7), ou l'étoile 1 après `:A1#` | 5″ | [carte 11] |
| `‹tolérance stabilité›` | écart entre deux positions rapportées pour juger la monture immobile : en AD/Dec suivi actif, en hauteur-azimut suivi arrêté (P10) | 5″ | [carte 11] |
| `‹tolérance horloge›` | écart entre l'avance du temps sidéral de la carte et celle de l'horloge monotone de Cyclops entre deux lectures | 0,5 s | [essai D6] |
| `‹surveillance›` | délai de la lecture de surveillance après un sync qui a démarré le suivi : la grâce de 10 s, et une marge (étape 9) | 12 s | [essai D5] |
| `‹surveillance suivi actif›` | délai de la lecture de surveillance après un sync fait suivi actif : les 0,25 s du contrôle de hauteur (F8), et une marge (étape 9) | 1 s | [essai D5] |
| `‹N séquences›` | séquences ratées de suite avant la suspension des syncs ; **ratée** : un abandon, 5h, 5i, une session perdue en séquence. Le compte est à la liaison : **il se remet à zéro sur une séquence faite (5d, 5f), ou à une ouverture**, et un pointage relancé ne le remet pas à zéro [arbitrage de l'architecte, 2026-10-18, E12 § 11] | 3 | — |
| `‹pause›` | durée de cette suspension : la liaison refuse `mount.sync` (`repeated_failures`), sans trame | 60 s | — |
| `‹lectures gardées›` | le nombre de lectures `:GXAS#` valides que la liaison garde, datées à l'envoi et à la réception, pour juger l'encadrement (§ 4.2) ; elles doivent couvrir l'âge d'une résolution, la fenêtre de pose comprise | 64 : 16 s à une lecture toutes les 250 ms ; [I : un paquet décodé de l'ordre de 200 octets, ≈ 13 Kio] | — |
| `‹tolérance centrage›` | écart entre la position relue à l'arrivée du goto de centrage et sa cible (contrat §§ 4.8, 6.3) ; le pointage l'emploie (S67), la liaison publie l'écart sans le juger | à fixer : aucune valeur n'est arbitrée (étude E12, C5) | — |
| `‹N restaurations›` | tentatives de restauration (étapes 6 et 7) | 2 | — |
| `‹tolérance montée›` | écart entre la hauteur-azimut relue à l'arrivée d'un `:MA#` et le point visé, suivi arrêté (contrat § 4.12) | 2′ | [essai D9] |
| `‹durée max d'un goto›` | attente de l'arrivée d'un goto `:MA#`, ou du goto de centrage `:MS#` (§ 5.11), attente d'arrivée de la carte comprise (H9) | 300 s | [essai D9] |
| `‹N montées›` | `:MA#` lancés vers un même point avant l'abandon | 2 | — |
| `‹RMS max›` | RMS au-delà duquel une séance est refusée (contrat § 4.17) | 60″ | les premières séances sur carte |
| `‹N abandons›` | `:AB#` envoyés avant de tenir l'abandon pour impossible | 2 | — |
| `‹attente utilisateur›` | attente d'un geste de l'utilisateur dans une séance : le centrage de la première mise en service (§ 4.7) | 10 min | — |
| `‹garde-fou mouvement›` | durée sans `renew` après laquelle la voie arrête un déplacement qu'elle a lancé (contrat § 13.1) | 0,5 s | étude E9, § 5.3 |
| `‹délai freinage›` | attente du guidage relu à 0 après un `:Q<d>#` de la voie | 2 s | [carte 1] ; la vitesse de rappel en vigueur |
| `‹N arrêts›` | `:Q<d>#` envoyés pour un même déplacement avant le `:Q#` (contrat § 13.1) | 2 | — |

**Une borne de plus, pour la liaison** : `‹durée max séquence›` borne aussi le temps pendant lequel
une séquence tient le fil, et donc l'attente d'une trame de la raquette (F10). Elle reste sous les
4 000 ms de la raquette portée (`4_Firmware/shc_cyclops_teenastro/Makefile`) ; la clôture d'une
séance, `‹délai(:A<n>#)›`, aussi [carte 13], [carte 17].

**Les paramètres de la tenue** (§ 5.11), repris de l'étude E11 (§§ 2.10 et 3.3). Leurs valeurs de
départ servent au banc hôte (ticket K6) ; le banc hôte, puis le banc à écran et le banc d'E-1, les
fixent. Rien n'y est réglé à la main sans une mesure enregistrée.

| Paramètre | Ce qu'il borne | Départ | Fixé par |
|---|---|---|---|
| `‹borne›` | \|ρ\| et \|δ\| d'un décalage de vitesse posé (contrat § 4.9) ; c'est aussi la borne du tort d'un décalage de vitesse orphelin (S83 à S86 ; R13) | ρ : 1 ; δ : 15″ par seconde sidérale | arbitrage de l'architecte, 2026-10-17 (E11-4) : la valeur du produit. Le banc à scène accélérée en prend une plus large, paramètre du banc, jamais celle du produit |
| `‹bail décalage›` | la durée sans pose ni renouvellement de la boucle après laquelle la liaison annule le décalage de vitesse (contrat § 6.4) | 5 s | arbitrage de l'architecte, 2026-10-17 (E11-1) ; [carte 22] |
| `‹période tenue›` | la cadence des mises à jour de la tenue : une par résolution valide | 1 s | E-2 |
| `‹latence›` τ | la latence de bout en bout, de `start_ns` de la trame (contrat caméra/solveur § 2.4, [E-2 M3]) à la commande posée ; ce n'est pas l'âge d'une résolution (G3) | mesurée à chaque résolution (publication − `start_ns`), plus l'attente publiée du fil | E-0, E-2 |
| T_c | la constante de temps de la contre-réaction sur l'écart | 4 s | le banc hôte, puis le banc à écran |
| T_d | la constante de temps de l'estimation de la dérive propre de la carte, dix fois T_c environ | 40 s | idem |
| `‹Δu max›` | la variation de la commande à chaque mise à jour : la carte n'a pas de rampe, une variation est un échelon de vitesse au moteur | l'équivalent de 1″/s sur le ciel | idem, et l'à-coup mesuré |
| `‹saut max›` | l'innovation au-delà de laquelle une résolution est écartée, et ne nourrit pas l'estimation (S90) | 5 σ_position | le bruit mesuré du solveur |
| `‹aveugle max›` | la durée sans résolution valide après laquelle la contre-réaction est coupée et la tenue passe à l'aveugle, `blind` : l'anticipation d'une fiche valide continue, et aucun délai ne l'arrête — seule une perte de validité (S89) | 10 s | — |
| `‹âge max tenue›` | l'âge d'une résolution (G3 ; contrat caméra/solveur § 2.4) à son arrivée, au-delà duquel elle est écartée, comptée manquante (S91) | 3 s | E-2 |
| `‹vitesse d'axe max›` | la vitesse d'axe, prévue par la géométrie, au-delà de laquelle la tenue se dit « zénith » (S77) ; la carte écrête à 16 | 12 | [carte 10], [carte 19] |
| `‹vitesse d'axe proche de zéro›`, `‹zone morte›` | le jeu : sous cette vitesse d'axe prévue, la contre-réaction a une zone morte sur l'écart, pour ne pas inverser l'axe à chaque résolution | à fixer | [carte 20] |
| `‹N lectures sans guidage›` | les lectures sans guidage avant la reprise, après une impulsion relue (S92) | 3 | étude E10 § 5.3 |
| `‹N divergence›` | les résolutions où l'écart croît pendant que la commande pousse contre lui, avant de juger la tenue divergente (S100) | 10 | le banc hôte |
| `‹durée saturation›` | la durée à la borne, l'écart ne décroissant pas, avant de juger la tenue divergente (S100) | 30 s | le banc hôte |
| `‹calibration à l'acquisition›` | la calibration de la réponse de la visée (deux petits échelons, l'un de ρ, l'autre de δ) à chaque acquisition, ou seulement quand S100 la demande | à fixer | le banc hôte (tickets K6, K7) [arbitrage de l'architecte, 2026-10-17, E11-9 : la calibration existe, son emploi à l'acquisition est ce paramètre] |
| `‹fenêtre mesure›` | la fenêtre des grandeurs glissantes que publie la tenue (l'écart quadratique, le pic, la dérive résiduelle) | 5 min | — |
| `‹écart goto›` | l'écart au-delà duquel, sur `‹N écart›` résolutions valides de suite : **que rien n'explique**, la tenue se relocalise sans bouger et se suspend (S90, « L'écart inexpliqué ») ; que les commandes de Cyclops expliquent, elle bascule au grand écart (« Le grand écart »). En dessous, le continu le rattrape | 1°, un vingtième du champ de la caméra | le banc ; le champ de l'oculaire, une question à l'humain |
| `‹écart reprise›` | l'écart sous lequel elle revient au continu après le goto de centrage ; plus petit que `‹écart goto›`, pour ne pas rebasculer aussitôt | `‹écart goto›` / 4 | idem |
| `‹N écart›` | les résolutions valides de suite, cohérentes entre elles, au-delà de `‹écart goto›` avant de juger l'écart (S90) | 3 | — |
| `‹rattrapage max›` | le temps de rattrapage de l'écart à la borne au-delà duquel la tenue lève l'alarme « le modèle n'explique plus », sans goto ni changement de phase, et continue sous ses bornes (« Le grand écart ») | 60 s | le banc |
| `‹stabilisation›` | le délai, après l'arrivée relue d'un goto, avant la première résolution retenue | 1 s | [carte 18] |
| `‹N centrages›` | les gotos de centrage pour une même cible avant « centrage impossible » (S67) | 2 | — |

*Remplace, ligne `‹bail décalage›`, « sans pose ni renouvellement du pointage » : la boucle pose le
décalage de vitesse [décision 1, #341 ; contrat de la conduite § 12, E7].*

*Remplace, ligne `‹aveugle max›`, « la contre-réaction est coupée, l'anticipation seule gardée », et
retire la ligne du second délai à l'aveugle (30 s), après lequel le décalage de vitesse était annulé
et la tenue suspendue : sans ciel, l'anticipation d'une fiche valide continue, et ce qui l'arrête est
une perte de validité, jamais le temps [H 2026-10-24 ; `plans/survie.md` § 5.1]. Une erreur
périodique prédite sur l'angle moteur vieillit avec la mécanique, pas avec l'heure.*
*Remplace, ligne `‹écart goto›`, « l'écart prédit au-delà duquel la tenue bascule au grand écart » ;
ligne `‹N écart›`, « avant la bascule » ; ligne `‹rattrapage max›`, « au-delà duquel elle bascule,
même sous `‹écart goto›` » : aucun grand mouvement automatique ne répond à un écart que rien
n'explique, et une rampe qui ne se rattrape pas est une alarme, pas un goto [H et A 2026-10-24 ;
`plans/survie.md` § 5.4, option C].*
*Remplace, ligne `‹durée saturation›`, « la durée à la borne » seule : un rattrapage à la borne qui
avance n'est pas une divergence (S100).*

`‹durée max d'un goto›`, ci-dessus, borne aussi le goto de centrage.

## 4. Les séquences, telles que Cyclops les joue

### 4.1 L'ouverture

C'est D5 (contrat § 2.5), avec trois précisions.

1. Cyclops envoie `#` seul. Il attend `‹délai max›`, puis `‹silence›`, et vide son tampon.
   - **Tout ce qu'il reçoit là est journalisé et classé** (F6). Le traitement est au § 5, S10.
   - Le contrat attend lui aussi `‹délai max›` (D5, point 1) : une réponse plus lente se mêlerait à
     celle de `:GVP#` et serait perdue.
2. `:GVP#` et `:GVN#`. Une réponse autre que `TeenAstro#`, et `1.6.11#` ou `1.6.12#`, arrête
   l'ouverture (S12).
3. `:GXrg#`, `:GXrt#`, `:GXEO#`, `:GXAS#`, `:Gtf#`, `:Ggf#` (contrat D5). Cyclops en tire H4 à H6, le
   type de monture (H3) et le lieu.
4. **Si la marque de séance est sur le Pi**, ou si une séance de Cyclops était en cours à la perte
   de session, Cyclops lit `:GXAn#` et joue la reprise du § 4.7.

L'ouverture se joue au démarrage de Cyclops, et après toute perte de session, quelle qu'en soit la
cause (monture muette, redémarrée, câble débranché). Les hypothèses qui bloquent sont H1, H4, H5 et
H6 : H1 fausse arrête l'ouverture (étape 2, S12) ; si H4, H5 ou H6 est fausse, Cyclops entre en
Lecture seule. Sinon, il entre en Prêt. Le type de monture (H3) n'en est pas une : lu et publié, il
ne bloque rien, quel qu'il soit (S14).

### 4.2 Les préconditions d'un sync

Elles se lisent dans un `:GXAS#` valide. Les étapes 1 et 3 du § 4.3 exigent P1 à P5 et P7 à P10, et
P11 en plus pour un sync correctif ; les lectures d'encadrement de la pose (P10) exigent P1 à P5,
P7 et P8.

| # | Précondition | Où | Pourquoi |
|---|---|---|---|
| P1 | non parqué | octet 0 bits 4-5 = 0 | `:CM#` est refusé parqué (`Command_C.cpp:10`) |
| P2 | aucun goto, attente comprise | octet 0 bit 1 = 0 et octet 100 bits 5-7 = 0 | refus silencieux ; une résolution prise en mouvement n'est pas la position (`MountQueriesTracking.cpp:35-38`) |
| P3 | aucun guidage | octet 3 bits 5-7 = 0 | idem |
| P4 | aucune spirale | octet 1 bit 7 = 0 | la spirale bouge la monture ; à son premier tour, elle n'a pas encore d'état de guidage, et `:CM#` serait accepté en mouvement (`MountQueriesTracking.cpp:498-507` ; `Command_M.cpp:288-300`) |
| P5 | moteurs actifs, pas de push-to | octet 5 bit 3 = 1 ; octet 5 bit 2 = 0 | H4, H6. Le type de monture n'y est plus (#201) : il ne bloque rien (contrat H3) |
| P6 | *retirée le 2026-10-15, par arbitrage de l'humain* ; c'était « suivi actif » | — | le recalage d'OPM synchronise une monture qui vient de démarrer, suivi arrêté (contrat §§ 0, 4.7, 6.8). Le suivi peut être arrêté : la séquence initiale le démarre (§ 4.3 ; F8). Le sync correctif, lui, exige P11. Le numéro reste, pour que P7 à P10 gardent les leurs |
| P7 | **erreur nulle** | octet 4 = 0 | la carte se tient elle-même pour en défaut ; une erreur de limite suit un arrêt du suivi par la sécurité, ou l'annonce pendant la grâce (F8) |
| P8 | **aucune séance d'alignement visible** | octet 99 = 0 et octet 100 bits 0-4 = 0 | une référence prise (octet 99 = 1) attend une seconde étoile, que le sync de Cyclops fournirait dans une séance `:AA#` (`Command_C.cpp:31-43`) ; une séance par étoiles en cours mesure les axes là où ils sont, et un sync entre deux étoiles déplace leur origine (`Command_A.cpp:259-264, 285-289`) |
| P9 | hypothèses H1, H5, H6, et lieu, vérifiés à l'étape 0 de la même séquence | § 4.3 | F3 : rien de cela n'est dans `:GXAS#` |
| P10 | **monture immobile hors suivi depuis la pose** | sur **toutes** les lectures valides de la liaison, de la lecture d'encadrement d'avant la pose jusqu'à l'étape 3 : le suivi (octet 0 bit 0) est le même ; les positions rapportées s'accordent à `‹tolérance stabilité›` près, **en AD/Dec (octets 12-27) si le suivi tourne, en hauteur-azimut (octets 28-43) s'il est arrêté** ; aucun décalage de vitesse non nul (octets 68 et 76) ; le temps sidéral de la carte avance comme l'horloge monotone de Cyclops, à `‹tolérance horloge›` près (R-horloge) [arbitrage de l'architecte, 2026-10-18, E12-2] | la résolution décrit le tube à l'instant de la pose ; un mouvement ou un sync d'un autre client depuis la rend fausse comme position du sync. Suivi arrêté, le tube est immobile en hauteur-azimut, et l'AD rapportée avance avec le temps sidéral : c'est la hauteur-azimut qui se compare (contrat § 6.2, étape 1). Un suivi qui démarre ou s'arrête entre deux lectures comparées a bougé le tube pour l'une des deux mesures |
| P11 | **suivi actif, pour le sync correctif seulement** | octet 0 bit 0 = 1 | la demande de l'utilisateur couvrait un démarrage du suivi, celui de la séquence initiale. Le sync initial l'a démarré, ou l'a trouvé actif. Un suivi arrêté au moment d'une correction l'a donc été par un autre client, ou par la sécurité de la carte : le relancer, c'est le tort que G4 interdit. Si P11 manque, pas de correction (§ 4.5). Ce n'est pas P6 : elle ne vaut pour aucune séquence initiale |

**L'encadrement, daté et jugé par la liaison** [arbitrage de l'architecte, 2026-10-18, E12-2,
option B]. Une résolution dont la pose n'est pas encadrée ne sert pas au sync.
- **Ce que la liaison garde** : ses `‹lectures gardées›` dernières lectures `:GXAS#` valides, celles
  de ses opérations comprises, chacune avec son numéro, l'état décodé, et **deux dates sur
  `CLOCK_BOOTTIME` : l'envoi de `:GXAS#` et la fin de la réception de sa réponse**. Cela ne coûte
  aucune trame : la lecture périodique tourne déjà, toutes les 250 ms.
- **Ce que le pointage lui donne** : la fenêtre de pose de la trame résolue, telle que la trame la
  porte — `start_ns`, `end_ns`, `uncertainty_ns`, `clock` (`7_Docs/contrat-camera-solveur.md`
  § 2.4). **La fenêtre d'encadrement est `[start_ns − uncertainty_ns, end_ns + uncertainty_ns]`.**
  Ce document ne suppose pas ce que représente l'horodatage du capteur : c'est `uncertainty_ns` qui
  le couvre (contrat caméra/solveur, § 2.4 ; l'essai de l'atelier du 2026-10-19 indique la fin de
  la pose, mais n'a pas été rejoué avec `cyclops-capture` sur le tag épinglé de libcamera, et le
  contrat reste `documented`).
- **Comment elle juge** :
  - *avant* : la dernière lecture **reçue** au plus tard au début de la fenêtre. Le paquet décrit un
    état antérieur à la fin de sa réception (contrat § 5.3) : il est d'avant la pose ;
  - *après* : la première lecture **envoyée** au plus tôt à la fin de la fenêtre. La carte calcule
    le paquet après avoir reçu `:GXAS#` : il est d'après la pose. Faute d'une lecture périodique,
    c'est celle de l'étape 1, que l'opération lit de toute façon ;
  - pas de lecture *avant* dans l'historique (une liaison qui vient de démarrer, une session
    rouverte pendant la pose), une fenêtre qui n'est pas encore close à l'étape 1, ou une horloge
    qui n'est pas `boottime` : la pose n'est pas encadrée, et le sync est refusé sans écriture
    (`not_still`) ;
  - P10 vaut sur toutes les lectures de *avant* à l'étape 3, pas sur les seules lectures
    d'encadrement : c'est plus strict, et ne refuse que ce qui a bougé ; aucune n'admet un décalage
    de vitesse non nul, qu'un petit décalage resté sous `‹tolérance stabilité›` le temps d'une pose
    rendrait invisible, tube en mouvement (S24) : la tenue annule le sien avant son sync (§ 5.11),
    et la liaison le vérifie au lieu de le croire.
- **L'écart à la pose, un fait, et son résidu** [arbitrage de l'architecte, 2026-10-18 :
  `‹encadrement max›` rejeté]. « Juste avant » et « juste après » sont « la lecture la plus proche » :
  l'écart entre elle et la fenêtre est borné par la période de la lecture, 250 ms, plus une opération
  qui tient le fil (une séquence du sync, ≈ 350 ms), **≈ 600 ms au pire** [I : étude E12 §§ 3.1,
  3.2]. Un mouvement contenu tout entier dans cet écart, et revenu au même point, ne se voit pas.
  Aucune situation nommée ne le demande ; si une le demande un jour, la garde viendra avec elle.
- **Ce que l'incertitude documentée coûte** [I : calcul]. Tant que la caméra publie `basis:
  "documented"`, `uncertainty_ns` vaut la durée de la pose d (contrat caméra/solveur § 2.4) : la
  fenêtre s'étend d'une pose de chaque côté, et finit à `start_ns` + 2 d pour un obturateur global
  (l'IMX296, `rows: "global"`) ; l'âge (G3), compté depuis `end_ns − uncertainty_ns`, retombe sur
  `start_ns`. L'écriture de `:CM#` vient au plus tôt ≈ 0,25 s après la fin de la fenêtre (étapes 0
  à 4, § 4.3), soit un âge d'au moins 2 d + 0,25 s : sous `‹âge max›` = 2 s, une pose de plus de
  ≈ 0,9 s ne sert pas au sync. C'est le prix de la garde de sûreté tant que la date n'est pas
  mesurée : la borne la plus tôt donne l'âge le plus grand, donc le refus quand on doute. Quand la
  caméra publiera `basis: "measured"`, l'incertitude mesurée remplacera la pose, l'âge cessera de
  dépendre de la durée de pose, et aucun lecteur ne changera.

P4, P7, P8 et P10 sont au contrat (§ 6.2, étape 1), qui les a reportés du § 9, point 1. P11 n'y est
pas, et n'a pas à y être : c'est une politique de Cyclops, plus stricte que le fil, que le contrat
laisse à ce document (contrat § 6).

### 4.3 Le sync

C'est le contrat § 6.2, numéroté de même, avec une étape 0, une étape 8 et une étape 9 ajoutées :
**l'opération `mount.sync` de la liaison** (`7_Docs/contrat-socket-liaison.md` § 4.6), qui joue
chacune de ces étapes, de 0 à 9, restauration comprise [arbitrage de l'architecte, 2026-10-17, Q1 ;
2026-10-18, E12-1]. Le pointage la demande, avec P, la fenêtre de pose de la trame résolue et la
sorte de séquence (`sequence` : `initial`, `corrective`, et `realign` au point 5).

**Qui fait quoi** [arbitrage de l'architecte, 2026-10-18, E12-1 ; étude E12 § 2].
- **À la liaison** : la séquence entière ; l'encadrement et P10 (§ 4.2) ; G3 au moment de `:CM#` ;
  P1 à P5 et P7 à P10, et P11 pour un correctif ; le classement par E et la restauration ; les
  verdicts ; la reprise après une perte de session (§ 4.4) et la marque « sync en vol » ; l'étape 9 ;
  le compte de `‹N séquences›` et la pause ; les suspensions après 5a et 5b. Ce sont des gardes sur
  l'état de la monture : la liaison refuse ce qui est dangereux même si le pointage le lui demande,
  et ne lui demande rien pour se protéger.
- **Au pointage** : quand et sur quoi synchroniser — la demande de l'utilisateur, la validité de la
  résolution (acceptée, étoiles, champ), P, le choix d'un correctif après un verdict (§ 4.5) — et
  ce qu'il dit à l'utilisateur (« recalage à refaire », « monture sans modèle », « heure non
  établie »). C'est la brique P3h, « le pointage, sans la tenue » [arbitrage de l'architecte,
  2026-10-18, E12-14] ; ce document ne la spécifie pas plus.
- **La règle des issues** : **refusée veut dire « rien n'a été écrit »**, que des lectures aient eu
  lieu ou non ; acceptée veut dire qu'au moins une trame d'écriture est partie, et le résultat dit
  ce qui a été fait et défait. Un échange raté en cours de séquence mène à D4, au classement et à la
  restauration, jamais à un refus après une écriture : c'est l'écart voulu à l'opération du décalage
  de vitesse, qui rend `exchange_failed` (`7_Docs/contrat-socket-liaison.md` §§ 4.5, 4.6). La
  liaison rend ce qu'elle relit, le verdict compris ; ce que le pointage en fait est à lui.

**Les déclencheurs : deux sortes de séquence.** Elles se jouent de même ; elles ne partent pas sur
la même chose, et elles ne traitent pas pareil un suivi arrêté.
- **La séquence initiale** ne part que sur une demande de l'utilisateur, puis avec une résolution
  valide et les préconditions. Les demandes sont « lancer OPM », qui la joue au bout du tronc, sur
  le chemin du recalage (§ 4.8), et « recaler maintenant ». Ces deux déclencheurs sont un
  **arbitrage de l'humain**, tiré de la note de conception d'OPM, tenue hors de ce dépôt comme les
  autres sources secondaires du contrat (contrat §§ 0, 12). Ce qui précède la séquence de « recaler
  maintenant » relève de cette note ; l'inventaire de ce paragraphe s'y applique tel quel.
  **Elle peut démarrer un suivi arrêté** : c'est l'effet que l'utilisateur demande, pas un résidu au
  sens de G4 (F8 ; contrat § 4.7).
- **Le sync correctif** (§ 4.5) part sans demande, sur un constat du § 5. Il exige P11.

**Règles qui valent à chaque étape.**
- **R-fraîcheur.** Une écriture se fonde sur la dernière lecture valide. Si, au retour de l'appel
  d'écriture, cette lecture a plus de `‹fraîcheur›`, l'écriture est tenue pour faite **sur un état
  périmé**. Entre la lecture et l'écriture, Cyclops ne fait rien qui puisse bloquer : ni écriture
  disque, ni journal synchrone, ni attente d'un autre fil.
- **R-horloge.** À chaque `:GXAS#` de la séquence, Cyclops compare l'avance du temps sidéral de la
  carte (octets 44-51, au centième de seconde sidérale, `TelTimer.hpp:125-131`) à celle de son
  horloge monotone multipliée par 1,00273791. Un écart au-delà de `‹tolérance horloge›` est un
  **saut d'horloge** : l'heure de la carte a changé (F5), ou Cyclops s'est figé sans le voir.
- **R-durée.** Au-delà de `‹durée max séquence›`, Cyclops passe au chemin d'abandon.
- **R-explication.** Pour classer une cible relue, Cyclops calcule **E**, l'ensemble des cibles que
  la carte peut tenir après les écritures de cette séquence quand au plus une de ces trames a subi
  une altération : un octet perdu, un octet changé, ou une troncature suivie de la trame suivante.
  E s'obtient en rejouant la lecture de la carte (`strtod` sans test de fin, puis les bornes ;
  `Command_S.cpp:91-100, 240-249`) sur chaque variante. Il est fini : environ 9 000 variantes par
  séquence, pour au plus 135 valeurs distinctes par coordonnée, soit quelques centaines de cibles
  [I : étude E12 § 6.1, sur une émulation de la lecture de la carte]. Une cible dans E est **à
  Cyclops** : personne d'autre ne l'a écrite. Une cible hors de E et de T0 est **à un autre
  client**. Une cible relue et une valeur de E se comparent à `‹tolérance cible›` près, pas au bit.
  **E(P) se calcule avant l'étape 0, E(T0) après les écritures de l'étape 6 et avant la lecture de
  l'étape 7** : aucun calcul de E ne s'intercale entre une lecture et l'écriture qui en dépend
  (R-fraîcheur) [arbitrage de l'architecte, 2026-10-18, E12-9]. Son test prend la carte pour
  oracle : la fausse monture, qui est le firmware. **E ne contient que des cibles** : une lettre de
  commande changée en route fait une autre commande, hors de E (R15).

**Étape 0 — vérification préalable.** `:GVP#`, `:GVN#`, `:GXrg#`, `:GXrt#`, `:GXEO#`, `:Gtf#`,
`:Ggf#`. H1, H5 et H6 doivent tenir, comme à l'ouverture. Cyclops garde le lieu lu. Cela refait
l'ouverture sans le `#` seul : un redémarrage de la carte que Cyclops n'aurait pas vu est rattrapé
ici.

**Étape 1 — `:GXAS#`.** P1 à P5 et P7 à P10 ; P11 pour un sync correctif. Cyclops note T0 (octets
52-67), le côté de pilier (octet 0 bit 7), le modèle (octet 1 bit 3), les références (octet 99, qui
vaut 0 par P8), le suivi (octet 0 bit 0), et le temps sidéral.

**Entre les étapes 1 et 2 — la marque « sync en vol »** [arbitrage de l'architecte, 2026-10-18,
E12-8 ; contrat § 6.2]. La liaison écrit sous `/run`, par écriture atomique, T0, P et le texte exact
de ses trames, puis **relit `:GXAS#`** : la cible vaut encore T0, et les préconditions de l'étape 1
tiennent ; sinon, abandon sans rien poser. La marque tombe ainsi entre deux lectures, jamais entre
une lecture et l'écriture qui en dépend (R-fraîcheur) ; la fenêtre de prise de R2 part de cette
relecture, et ne s'allonge pas. Elle coûte un échange, ≈ 35 ms par sync [I]. La marque est effacée à
la fin de l'étape 7, ou du chemin d'abandon ; une liaison relancée la trouve à son ouverture (§ 4.4).
Elle n'est ni la marque « en vol » du décalage de vitesse (contrat § 6.4), ni la marque de séance
(§ 4.7), et ne prend pas son nom.

**Étape 2 — `:SrL` puis `:SdL`, avec P.** Chacune doit répondre `1`. Les valeurs de Cyclops sont
toujours dans les bornes : un `0` ne peut venir que d'une réponse ou d'une trame altérée, et il est
traité comme une réponse invalide. Toute autre issue que `1` mène à D4, puis au classement de la
cible relue : T0 → abandon sans rien restaurer ; dans E → restauration (étapes 6 et 7), puis abandon ;
autre → abandon sans y toucher.

**Étape 3 — `:GXAS#`.** La cible relue vaut P ; les préconditions de l'étape 1 tiennent ; le côté, le
modèle, les références et le suivi n'ont pas bougé. Sinon : cible dans E, ou préconditions perdues
avec une cible à Cyclops → restauration, puis abandon ; cible revenue à T0 (la pose a été défaite :
par la sécurité à la maison, F9, ou par un autre client qui a reposé T0) → abandon sans rien
restaurer ; cible à un autre client → abandon sans y toucher.

**Étape 4 — `:CM#`.** Juste avant d'écrire, la liaison vérifie l'âge de la résolution (G3) et la
fraîcheur de l'étape 3 : une résolution trop vieille mène au chemin d'abandon, la cible restaurée.
Au retour de l'écriture, elle vérifie l'âge de nouveau, comme R-fraîcheur : trop vieille, c'est 5g,
cause `stale` [arbitrage de l'architecte, 2026-10-18, E12-3]. La réponse attendue est `N/A#`. Rien
veut dire refus ou réponse perdue ; l'étape 5 tranche.

**Étape 5 — `:GXAS#`.** Le verdict se lit dans cet ordre ; le premier cas qui s'applique l'emporte.

| # | Ce que montre la relecture | Verdict | Suite |
|---|---|---|---|
| 5a | octet 99 passé de 0 à 1 | sync absorbé par une séance `:AA#` (R4) | restauration selon la cible ; Lecture seule, motif « séance d'alignement » : les syncs suspendus, cause `aa_session` (§ 3.1) |
| 5b | côté de pilier changé | demande de côté consommée (R4) | restauration selon la cible ; Lecture seule, motif « côté de pilier » : les syncs suspendus, cause `pier_side`, jusqu'au retour de l'octet 0 bit 7 à sa valeur d'avant le sync, ou à une ouverture (§ 3.1) |
| 5c | cible à un autre client, position = cette cible | sync fait sur la cible d'un autre client (contrat § 6.2) | aucune restauration ; sync correctif (§ 4.5) |
| 5d | cible à un autre client, position = P | sync fait, cible remplacée après | aucune restauration ; étape 9 |
| 5e | cible à un autre client, position ni P ni cette cible | inconnu | aucune restauration |
| 5f | cible = P, position = P, modèle inchangé, pas de saut d'horloge, `:CM#` écrit frais | **sync fait** | restauration ; étape 8 ; étape 9 |
| 5g | cible = P, position = P, mais modèle changé, saut d'horloge ou `:CM#` écrit sur un état périmé | sync douteux | restauration ; sync correctif |
| 5h | cible = P, position ≠ P, aucune réponse à `:CM#` | sync refusé : l'état a changé entre les étapes 3 et 4 ; les préconditions relues disent pourquoi | restauration ; abandon |
| 5i | cible = P, position ≠ P, `N/A#` ou réponse invalide | inconnu : accepté puis défait, ou réponse perdue | restauration ; abandon. **Pas de sync correctif** [arbitrage de l'architecte, 2026-10-18, E12-10] : 5i vient d'abord d'une réponse perdue ou de la tolérance manquée (S37), et un correctif à chaque 5i nourrirait S37 ; le `:CA#` d'une trame changée en route (R15) reste dit, borné par sa probabilité |

Toutes les issues passent ensuite par l'étape 8.

**Ce que montre aussi la relecture d'un sync fait** (5d, 5f, 5g) :
- **le suivi tourne** : si l'étape 3 le montrait arrêté, le sync l'a démarré, et la grâce de 10 s est
  ouverte (F8). Un suivi relu arrêté après un sync fait l'a été par un autre client ou par la
  sécurité entre l'exécution et la lecture (S23, S36) ;
- **l'erreur** : une erreur d'axe (octet 4 = 4 ou 5) se voit dès cette lecture quand la grâce est
  ouverte, et une erreur de hauteur peut s'y voir quand le suivi tournait déjà (F8). C'est S36 ; le
  verdict ne change pas : la position relue est celle que la résolution a donnée.

**Étape 6 — restauration : `:SrL` puis `:SdL`, avec T0.** Elle n'a lieu que si la dernière lecture,
fraîche, montre une cible à Cyclops (P ou E). Sinon Cyclops relit d'abord. L'AD vaut l'octet 52
multiplié par 15, ramené dans [0, 360].

**Étape 7 — `:GXAS#`.** La cible relue vaut T0 à `‹tolérance cible›` près. Si elle est dans
l'ensemble E de la restauration, Cyclops recommence les étapes 6 et 7, au plus `‹N restaurations›`
fois en tout. Si elle est à un autre client, il n'y touche plus.

**Étape 8 — vérification de clôture.** `:GXrg#`, `:GXrt#`, `:GXEO#`, `:Gtf#`, `:Ggf#`. Tout doit valoir
ce que l'étape 0 a lu. Sinon, une hypothèse ou le lieu a changé pendant la séquence (R5) : un sync
fait est déclassé en douteux. Si une hypothèse est maintenant fausse, Cyclops passe en Lecture
seule. Si elle est revenue, ou si seul le lieu a changé, il demande un sync correctif.

**Étape 9 — surveillance.** Après un sync fait, la liaison relit `:GXAS#` une fois, **sans trame
de plus** : c'est la première de ses lectures périodiques après l'échéance, qu'elle publie avec
l'erreur (octet 4) et le suivi relus (`sync_watched`). Le pointage n'a rien à redemander ; mort
entre-temps, la surveillance a lieu quand même [arbitrage de l'architecte, 2026-10-18, E12-6].
L'échéance :
- au bout de `‹surveillance›` **si le sync a démarré le suivi** (octet 0 bit 0 = 0 à l'étape 3) : la
  sécurité n'agit sur la hauteur, et n'arrête le suivi sur une limite d'axe, qu'à la fin de la grâce
  de 10 s ;
- au bout de `‹surveillance suivi actif›` **si le suivi tournait déjà** : sans grâce, la sécurité
  agit en environ 0,25 s pour la hauteur, au tour de boucle suivant pour un axe (F8).

C'est la lecture qui voit la sécurité de la carte agir après le sync (S36). Une erreur d'axe pendant
la grâce se voit déjà à l'étape 5.

**Le chemin d'abandon.** Cyclops relit `:GXAS#`. Si la cible est à Cyclops, il la restaure (étapes 6
et 7). Puis il joue l'étape 8, efface la marque « sync en vol », et revient en Prêt, sauf motif de
Lecture seule. La restauration
n'est jamais retenue par une hypothèse tombée en cours de séquence : `:SrL` et `:SdL` posent la cible
telle quelle, sans dépendre de H4 à H6 (`Command_S.cpp:91-100, 240-249`), et la restauration remet ce
que Cyclops a pris (contrat § 6.1).

### 4.4 La reprise d'une séquence après une perte de session

Si la session est perdue pendant une séquence, la liaison vivante, elle garde **en mémoire** T0, P,
le texte exact de ses trames, l'étape atteinte, si `:CM#` a été écrit, et E(P) et E(T0) : une
« séquence à reprendre » [arbitrage de l'architecte, 2026-10-18, E12-7]. Le client reçoit tout de
suite le refus `mount_mute`, avec le détail « reprise à la réouverture » : aucune attente non bornée
(G2). La reprise n'est pas un rejeu : elle ne renvoie ni pose ni `:CM#`, elle ne fait que restaurer.

**À la réouverture**, après D5 et l'annulation du décalage de vitesse marqué (contrat § 6.4, « À
l'ouverture »), avant de servir la file, la liaison lit la cible :
- si elle est à Cyclops (P ou E), et que l'état n'est pas celui d'une carte redémarrée (F4 : à la
  maison ou parquée, suivi arrêté, cible 0/0), elle restaure T0 (étapes 6 et 7) ;
- sinon, elle n'y touche pas.

Les trames des deux reprises ne se touchent pas (décalage de vitesse, cible) : leur ordre n'en
change pas l'effet [I], et il est fixé ainsi. La liaison publie la reprise (`sync_resumed`, avec
`cm_written`, la cible relue et sa classe, ce qu'elle a restauré), puis oublie T0 et P. Un sync dont
la relecture n'a pas eu lieu est tenu pour inconnu : le pointage, s'il le veut, demande un correctif
(§ 4.5). La séquence compte comme ratée dans `‹N séquences›` (S05).

**La liaison morte en pleine séquence** : la marque « sync en vol » (§ 4.3, entre les étapes 1 et
2) tient la même séquence à reprendre sous `/run`, qui survit à la relance de la liaison par le
superviseur. À l'ouverture d'une liaison relancée, avec la marque, la même reprise se joue sur ce
qu'elle contient, publiée `sync_resumed`, cause `mark`, puis la marque est effacée
[arbitrage de l'architecte, 2026-10-18, E12-8]. **Le Pi redémarré** perd `/run`, et la marque avec
lui : c'est R3.

### 4.5 Le sync correctif

C'est une séquence ordinaire, sur une **nouvelle** résolution, dont la pose commence après la
lecture qui a motivé la correction. Toutes les préconditions s'appliquent, **P11 comprise**. Il n'y a
rien d'autre à faire : un sync fait sur une résolution valide remplace celui qui a mal tourné, et
c'est la seule réparation que le fil permette. Les séquences correctives comptent dans
`‹N séquences›`.

**La liaison voit, le pointage décide, la liaison garde** [arbitrage de l'architecte, 2026-10-18,
E12-1 ; étude E12 § 2.3]. Chaque déclencheur ci-dessous est vu par la liaison et rendu au
pointage : les verdicts 5c et 5g (avec les causes de 5g : `model_changed`, `clock_jump`, `stale`,
`closing`) dans le résultat de `mount.sync` ; S03 par `sync_resumed`, `cm_written` vrai ; S10 et R1
par l'événement `residue`, classe `N/A#`. Le pointage décide de demander `mount.sync` avec
`sequence: "corrective"`, et cite la lecture qui a motivé la correction (`motivated_by`). La
liaison garde le reste : **P11** (un suivi arrêté donne le refus `tracking_stopped`, rien n'est
écrit, S54) ; **la nouveauté de la résolution** (la fenêtre d'encadrement doit commencer après la
réception de la lecture citée, sinon le refus `no_solve`, rien n'est écrit) [I : l'étude ne nomme
pas ce refus ; c'est une résolution qui ne sert pas, pas une requête mal formée] ; **le compte**
dans `‹N séquences›`. La liaison ne rend pas « un correctif est voulu » : c'est au pointage de le
lire.

**Ses déclencheurs**, tous autonomes : les verdicts 5c et 5g ; l'étape 8 (une hypothèse revenue, ou
le lieu changé) ; S03 (une perte de session après l'écriture de `:CM#`) ; S10 et R1 (un `N/A#` au `#`
de l'ouverture) ; S17 (l'heure qui saute après `:CM#`) ; S18 (le lieu changé à l'étape 8) ; S20 et
S26 (une cible ou une maison d'un autre client dans la fenêtre de `:CM#`) ; S35 et R7 (un `:CM#` écrit
sur un état périmé) ; R6 (un sync sur 0/0). **5i n'en est pas un** [arbitrage de l'architecte,
2026-10-18, E12-10] : ni un sync relu défait, ni un `:CM#` changé en `:CA#` en route (R15).

**Si P11 manque, il n'y a pas de correction.** Cyclops n'émet rien, signale « recalage à refaire »
(§ 3.1), et attend une nouvelle demande de l'utilisateur, qui jouera une séquence initiale. Le motif
est celui de P11 (§ 4.2) : un suivi arrêté au moment d'une correction ne l'a pas été par le sync de
Cyclops, et l'utilisateur seul peut demander qu'on le relance.

### 4.6 OPM : le tronc et la montée de 45°

C'est le contrat § 6.5, sur une demande « lancer OPM ». Cyclops passe En séquence.

1. **Une séance interrompue d'abord.** Si la marque de séance est sur le Pi et que Cyclops est en
   Lecture seule, motif « séance interrompue » (§ 4.7, reprise), la demande de l'utilisateur couvre
   l'abandon de cette séance : `:AB#`, relu (octet 100 bits 0-4 = 0, octet 1 bit 3 = 0, `:GXAn#` =
   `0#`), puis la marque est effacée. C'est ce qui lève le motif ; Cyclops repasse en Prêt, et la
   suite du tronc se joue.
2. **L'étape 0 du § 4.3** : versions, réfraction, mode de recalage, lieu (D5).
3. **`:GXAS#`, avant tout mouvement** (contrat § 6.5, étape 2). Cyclops lit et publie la date,
   l'heure et le lieu, avec ce qu'en dit le GNSS. Il exige l'état de départ : P1 à P5 et P7. Il lit
   le chemin :
   - **séance par étoiles visible** (octet 100 bits 0-4 ≠ 0), sans marque de Cyclops : elle est à un
     autre client. OPM n'a pas lieu : Lecture seule, motif « séance d'alignement » (S27) ;
   - **décalage œil–tube inconnu** : la première mise en service (§ 4.7), modèle valide ou non
     (contrat § 6.7) ;
   - **décalage œil–tube connu, modèle valide** (octet 1 bit 3 = 1) : le recalage (§ 4.8) ;
   - **décalage œil–tube connu, pas de modèle** : la construction (§ 4.7).
   La hauteur h et l'azimut a relus fixent **le point de la montée, (a, h + 45°)**, que Cyclops garde
   pour tout le tronc : une montée refaite vise ce même point, jamais une hauteur relue après un
   mouvement (§ 9, point 12).
4. **`:Sz` puis `:Sa`**, sous la forme canonique (contrat § 4.11). Chacune doit répondre `1` ; un `0`
   est une réponse invalide (D4), et rien ne relit la cible posée.
5. **`:GXAS#` frais, puis `:MA#`.** La lecture, de moins de `‹fraîcheur›` au retour de l'écriture de
   `:MA#`, montre P1 à P4 : jamais de `:MA#` sur un goto, attente comprise (contrat § 8). La réponse
   doit être `0`. Tout autre caractère est un refus (contrat §§ 4.8, 4.12) : S39.
6. **L'arrivée.** `:GXAS#` toutes les `‹période de reprise›`, jusqu'à ce que l'octet 0 bit 1 et
   l'octet 100 bits 5-7 soient à 0, au plus `‹durée max d'un goto›`. La hauteur et l'azimut relus
   valent (a, h + 45°) à `‹tolérance montée›` près. Si le suivi tournait au départ, les consignes
   avancent avec lui pendant le goto (contrat § 4.12) : Cyclops élargit la tolérance de l'arc que le
   ciel parcourt pendant la durée mesurée du goto, 15″ par seconde au plus. Sinon : S40.
7. **La résolution**, encadrée (P10). Suivi arrêté, le tube est immobile en hauteur-azimut.

**La montée de 45° et son `:MA#` sont vérifiés en alt-az ; non vérifiés en équatoriale** (contrat
H3, « Limite de vérification ») : c'est une limite de vérification, pas un refus. Rien ne refuse
OPM sur un autre type de monture, et la liaison publie ce constat avec le type (`mount_type`,
`7_Docs/contrat-socket-liaison.md` § 3.1).

À la fin du tronc, rien n'est posé dans la monture hormis la cible en hauteur-azimut, et « à la
maison » est effacé (contrat § 6.5). **Le chemin d'abandon du tronc** n'a donc rien à défaire :
Cyclops cesse d'émettre, le signale, et revient en Prêt. Il n'émet jamais `:Q#` pour arrêter une
montée (contrat § 8) : un goto en cours va à son terme.

### 4.7 OPM : la séance d'alignement et sa marque

C'est la construction (contrat § 6.6) et la séance provisoire de la première mise en service
(contrat § 6.7). Cyclops passe En séance au moment où il pose sa marque.

**La marque de séance.** Un fichier sur le stockage persistant du Pi, écrit et rendu durable avant
l'émission de `:A0,r<n>#`, qui dit qu'une séance de Cyclops peut être ouverte sur la carte. Il porte
n, le chemin (construction ou mise en service) et la date de la carte à l'ouverture. Cyclops
l'efface après l'émission de `:AW#`, ou après un `:AB#` relu, ou quand une relecture montre que sa
séance n'existe plus. Ce n'est pas le journal que R3 écarte : c'est une écriture par séance, que le
contrat demande (§ 6.6), et elle ne sert qu'à savoir, après un redémarrage de Cyclops, qu'une séance
peut être restée ouverte.

**Règles de la séance**, en plus de celles du contrat § 6.6.
- **Avant chaque commande de la séance** (`:A0,r<n>#`, `:A<k>#`, `:MA#`), un `:GXAS#` de moins de
  `‹fraîcheur›` au retour de l'écriture montre : aucun goto, aucun guidage, non parqué (contrat § 8),
  et, une fois la séance ouverte, la phase et l'étoile attendues.
- **Une étoile suit G3** : sa résolution est valide, encadrée comme celle d'un sync, et son âge au
  retour de `:A<k>#` est d'au plus `‹âge max›`. La séance tourne, suivi actif depuis `:A0,r<n>#` :
  P10 compare l'AD/Dec. Pour l'étoile 1, la pose est celle du tronc, encadrée suivi arrêté (P10 en
  hauteur-azimut), avant `:A0,r<n>#` : le contrat la propage à l'instant de `:A1#`, sans attente
  entre `:A0,r<n>#` et `:A1#` (§ 6.6, étape 4). L'âge vaut pour elle aussi.
- **Une réponse qui manque** mène à D4 : `:GXAS#`, et `:GXAn#` pour une étoile, disent si la trame a
  pris effet (contrat § 4.14). Si elle l'a pris comme attendu, la séance continue ; sinon, elle
  s'interrompt. `:A0,r<n>#` et `:A<k>#` ne sont jamais renvoyés.
- **L'interruption** : `:AB#`, qui répond `1`, relu (octet 100 bits 0-4 = 0, octet 1 bit 3 = 0,
  `:GXAn#` = `0#`), puis la marque effacée. Cyclops revient en Prêt et signale « monture sans
  modèle » (R9). Un `:AB#` sans réponse, ou que la relecture ne montre pas, se renvoie, au plus
  `‹N abandons›` fois en tout : renvoyé, il ne fait que ce que le premier aurait fait
  (`Command_A.cpp:345-356`). Au-delà, Lecture seule, motif « séance non abandonnée », marque gardée.
- **Ce qui l'interrompt** : ce que le contrat liste (§ 6.6, « ce qui l'interrompt proprement »), et
  `‹attente utilisateur›` dépassée.
- **L'acceptation** est celle du contrat § 4.17, sans rien de moins : un échec masqué de l'ajustement
  final n'arrive pas à n ≥ 4, sauf par un RMS non fini, que l'acceptation refuse [I : contrat § 4.17].
  Refusée : l'interruption. Acceptée : `:AW#`, puis la marque effacée. **Jamais `:AW#` sur un modèle
  que l'acceptation n'a pas jugé**, et jamais sur le seul octet 1 bit 3 (contrat §§ 4.16, 8).
- **`:AW#` sans réponse** : D4. Rien sur le fil ne montre l'enregistrement : `:AW#` n'est pas renvoyé.
  Cyclops efface sa marque et signale l'enregistrement non confirmé ; le prochain démarrage de la
  carte le dira, à l'octet 1 bit 3 que relit le tronc.

**La reprise après une perte de session**, Cyclops sans redémarrer, donc sachant ce qu'il a envoyé.
Après l'ouverture, `:GXAS#` et `:GXAn#` :
- **la carte a redémarré** (F4 ; `:GXAn#` = `0#`, octet 100 = 0) : la séance n'existe plus, et le
  modèle enregistré avait été effacé à son ouverture. Marque effacée ; « monture sans modèle » (R9) ;
- **la séance est visible, et c'est la sienne** : l'étoile relue et `:GXAn#` sont ceux qu'ont laissés
  ses trames, la dernière entrée ou non. Cyclops l'interrompt, comme pour une réponse qui manque ;
- **la séance est close sur sa dernière étoile** (`:A<n>#` envoyé ; octet 100 = 0, octet 1 bit 3 = 1,
  `:GXAn#` = n) : l'acceptation, puis `:AW#` ou l'interruption, comme sans la perte ;
- **une autre séance est visible**, ou la sienne a été close ou abandonnée par un autre : elle n'est
  plus à Cyclops (un `:A0…#` d'un autre client a remplacé la sienne, contrat § 4.13). Il n'y touche
  pas (contrat § 8, `:AB#`) ; marque effacée ; P8 décide de la suite (S27).

**La reprise après un redémarrage de Cyclops** : la marque est là, et Cyclops ne sait plus ce qu'il a
envoyé. Après l'ouverture, `:GXAS#` et `:GXAn#` :
- **une séance par étoiles est visible** : Lecture seule, motif « séance interrompue », signalée.
  Cyclops ne l'abandonne pas de lui-même : la marque dit qu'il en a laissé une, pas que celle qu'il
  voit est la sienne. Son absence a pu durer, et un autre client a pu en ouvrir une par-dessus ; le
  fil ne dit pas à qui elle est (contrat § 6.5, étape 2). L'utilisateur, à l'instrument, le sait :
  sa demande suivante, « lancer OPM », l'abandonne (§ 4.6, point 1) ;
- **aucune séance n'est visible** : elle est finie, close, abandonnée, ou effacée par un redémarrage
  de la carte. Cyclops efface la marque, journalise l'octet 1 bit 3 et `:GXAn#`, et ne fait rien
  d'autre : ni acceptation, ni `:AW#`, ni `:AB#`. Un modèle clos sans `:AW#` tient en RAM jusqu'au
  prochain démarrage de la carte, puis la monture est sans modèle (R9).

### 4.8 OPM : le recalage

C'est le contrat § 6.8 : le tronc (§ 4.6), puis **une séquence initiale du § 4.3**, avec P, la
position du tube. Le suivi peut être arrêté, et il l'est au démarrage : le sync le démarre, ouvre la
grâce de 10 s et met fin à la lecture du GNSS (F7, F8). La surveillance se joue au bout de
`‹surveillance›`.

En plus du § 4.3 :
- **aux étapes 1 et 3**, l'octet 1 bit 3 vaut 1 : le modèle que le tronc a lu est toujours là.
  Sinon, il a été effacé depuis le tronc par un autre client : le chemin a changé, le recalage n'a
  pas lieu (S53) ;
- **à l'étape 5**, l'octet 1 bit 3 vaut toujours 1, l'octet 99 et l'octet 100 bits 0-4 toujours 0
  (contrat § 6.8, étape 3) ;
- **rien n'est enregistré** : ni `:AW#`, ni aucune commande d'alignement, ni `:A0`, ni `:AB#`, qui
  effaceraient le modèle enregistré (contrat § 8).

Son chemin d'abandon est celui du § 4.3.

## 5. L'inventaire

Chaque situation donne :
- **Source** : la section du contrat, ou le code ;
- **Détecte** : ce que Cyclops observe ;
- **Fait** : ce qu'il fait ;
- **N'émet pas** : ce qu'il s'interdit ;
- **Revient en** : son état ensuite (§ 3.1) ;
- **Laisse** : la monture, comparée à ce qu'elle serait sans Cyclops (G4) ;
- **Preuve** : le test hôte, ou l'essai sur carte.

Les situations S01 à S37 valent pour toute séquence du § 4.3 : la séquence initiale, le sync
correctif, et donc le recalage d'OPM (§ 4.8). Celles d'OPM sont aux §§ 5.6 à 5.9. Celles de la
liaison, au § 5.10, disent en plus ce que devient la cible de Cyclops. Celles de l'étape du guidage,
S65 à S101, sont au § 5.11.

### 5.1 La ligne et la carte

**S01 — Monture muette ou absente à l'ouverture.** Carte éteinte, encore en démarrage, câble
débranché.
- *Source* : contrat § 2.3 (la carte ne parle jamais la première) ; D3 ; F4.
- *Détecte* : `‹délai(:GVP#)›` expiré, `‹N échecs›` fois de suite.
- *Fait* : reste Hors session ; nouvelle ouverture toutes les `‹période de reprise›`.
- *N'émet pas* : rien d'autre que `#`, `:GVP#`, `:GVN#`.
- *Revient en* : Hors session, puis Prêt ou Lecture seule à la première ouverture réussie.
- *Laisse* : rien n'a été posé.
- *Preuve* : `deg_s01_muette_ouverture` ; [carte 6].

**S02 — Monture muette en session, hors séquence.**
- *Source* : D3, D4.
- *Détecte* : `‹N échecs›` échanges ratés de suite, `:GXAS#` de réconciliation compris.
- *Fait* : perte de session ; ouverture complète (§ 4.1) toutes les `‹période de reprise›`.
- *N'émet pas* : aucune écriture.
- *Revient en* : Hors session.
- *Laisse* : rien n'a été posé.
- *Preuve* : `deg_s02_muette_en_session`.

**S03 — Monture muette pendant une séquence.**
- *Source* : D4 ; contrat § 6.2 ; F1.
- *Détecte* : comme S02, à n'importe quelle étape.
- *Fait* : perte de session, puis reprise (§ 4.4). Selon l'étape :
  - avant l'étape 2 : rien n'a été posé ;
  - de l'étape 2 à l'étape 4 : la cible peut être à Cyclops ; la reprise la restaure si elle l'est
    encore ;
  - après l'écriture de `:CM#` : le sync est inconnu ; la reprise restaure la cible si elle est à
    Cyclops, et un sync correctif suivra si les préconditions le permettent, P11 comprise (§ 4.5) ;
  - pendant la restauration : la reprise la refait si la cible est encore à Cyclops.
- *N'émet pas* : aucune écriture renvoyée avant qu'un `:GXAS#` valide ait montré son effet (D4) ;
  aucune restauration sur une carte redémarrée.
- *Revient en* : Hors session, puis Prêt.
- *Laisse* : la cible de l'autre client restaurée si personne n'y a touché ; sinon celle qu'un autre
  a posée. Si Cyclops redémarre au lieu d'attendre, c'est R3.
- *Preuve* : `deg_s03_muette_avant_cm`, `deg_s03_muette_apres_cm`,
  `deg_s03_muette_pendant_restauration` ; la reprise (§ 4.4) :
  `deg_s03_reprise_restaure_t0_a_la_reouverture`,
  `deg_s03_reprise_ne_restaure_pas_une_carte_redemarree` ; le correctif que le pointage demande :
  `tenue_s03_sync_inconnu_demande_un_correctif` ; la part de la liaison déjà tenue, une opération
  répondue et jamais rejouée, la session perdue : `deg_s03_operation_interrompue_par_une_monture_muette`.

**S04 — Réponse en retard.** Un autre client bloque la boucle (focuser : 500 ms ; `:GXAS#` avec
focuser : 20 ms de plus).
- *Source* : contrat §§ 2.2, D3, D4 ; `Command_Focuser.cpp:86-121` ; `Command_GX.cpp:201-207` ; F1.
- *Détecte* : `‹délai(c)›` expiré ; la réponse tardive arrive ensuite et rend invalide celle du
  `:GXAS#` de D4.
- *Fait* : D4 jusqu'à un `:GXAS#` valide ; l'étape reprend sur ce qu'il montre. Une écriture
  tardive a pris effet avant ce `:GXAS#` (F1) : elle est vue, et jamais renvoyée.
- *N'émet pas* : la même écriture deux fois ; une écriture sur une lecture de plus de
  `‹fraîcheur›`.
- *Revient en* : l'étape interrompue, ou Hors session après `‹N échecs›`.
- *Laisse* : comme une séquence normale.
- *Preuve* : `deg_s04_reponse_tardive_ecriture`, `deg_s04_reponse_tardive_lecture` ; [carte 1],
  [carte 2] ; la fausse monture tient la boucle bloquée [test
  `point_03_a_held_loop_delays_the_reply_past_the_clients_timeout`].

**S05 — Lenteur durable.** Un autre client interroge sans cesse un focuser, ou la carte répond
toujours au-delà de `‹délai(c)›`.
- *Source* : contrat § 2.2 ; D3.
- *Détecte* : des séquences abandonnées de suite, ou des pertes de session répétées.
- *Fait* : après `‹N séquences›` séquences ratées de suite, la liaison suspend les syncs pendant
  `‹pause›` : elle refuse `mount.sync` (`repeated_failures`) sans trame, et publie
  `syncs_suspended`, cause `repeated_failures`. Le compte est le sien : un pointage relancé ne le
  remet pas à zéro ; une séquence faite (5d, 5f), ou une ouverture, si (§ 3.2).
- *N'émet pas* : aucune écriture pendant la suspension.
- *Revient en* : Lecture seule, motif « échecs répétés », puis Prêt après `‹pause›`.
- *Laisse* : comme S03 pour chaque séquence interrompue.
- *Preuve* : `deg_s05_lenteur_durable`, `deg_s05_pause_apres_n_sequences_ratees`,
  `deg_s05_pointage_relance_trouve_la_pause` ; [carte 1].

**S06 — Octets inattendus.** Des octets arrivent avant un envoi, ou après la réponse attendue.
- *Source* : D1, D4 ; contrat § 2.3 : la carte ne parle qu'en réponse. Un octet inattendu est donc
  une réponse tardive, la trace d'un résidu (F6), du bruit, un artefact de redémarrage de la carte
  [carte 5], ou le signe que H2 est fausse.
- *Détecte* : le vidage de D1, ou des octets au-delà de la forme attendue.
- *Fait* : journalise les octets ; D4.
- *N'émet pas* : rien avant le `:GXAS#` de D4.
- *Revient en* : l'étape interrompue, ou Hors session après `‹N échecs›`.
- *Laisse* : inchangé par l'incident lui-même.
- *Preuve* : `deg_s06_octets_orphelins` ; [carte 5].

**S07 — Réponse invalide.** Forme inattendue, longueur au-delà du maximum plus un, `:GXAS#` qui
échoue à la validation (contrat § 5.2), caractère hors de l'alphabet, `0` à un `:SrL`, un `:SdL`, un
`:Sz` ou un `:Sa`.
- *Source* : contrat §§ 2.4, 4.11, 5.2 ; D4.
- *Détecte* : la validation de la réponse.
- *Fait* : D4.
- *N'émet pas* : aucune écriture avant la relecture.
- *Revient en* : l'étape interrompue.
- *Laisse* : inchangé par l'incident.
- *Preuve* : `deg_s07_gxas_somme_fausse`, `deg_s07_srl_repond_zero`.

**S08 — Réponse d'un caractère altérée en une autre réponse valide.** Un `1` lu `0`, ou l'inverse.
- *Source* : contrat § 4.5 ; G1.
- *Détecte* : rien sur la réponse elle-même ; la relecture tranche.
- *Fait* : l'étape 2 relit toujours la cible avant de conclure ; un `0` mène à D4 (S07), un `1` à
  l'étape 3.
- *N'émet pas* : aucune conclusion sur la seule réponse.
- *Revient en* : la suite de la séquence, selon la relecture.
- *Laisse* : comme une séquence normale.
- *Preuve* : `deg_s08_un_lu_zero`, `deg_s08_zero_lu_un`.

**S09 — Trame de Cyclops altérée en route.** Un octet perdu ou changé sur la ligne.
- *Source* : contrat § 2.1 ; `CommandSerial.cpp:41-57` ; `Command_C.cpp:10-12`.
- Quatre effets possibles :
  - le `:` est touché : la trame est rejetée sans réponse ;
  - le `#` est touché : la trame se colle à la suivante, et elles sont exécutées comme une seule,
    avec la réponse de la première ;
  - un chiffre, le signe, ou la lettre de coordonnée est touché : la trame est acceptée avec une
    autre valeur, ou sur l'autre coordonnée (`:SdL` en `:Sr…`) : c'est le terrain de E ;
  - **une lettre de commande est touchée** : la trame devient une autre commande de la carte, qui
    peut écrire l'EEPROM, lancer un mouvement ou changer l'état de la monture, et répondre ce que
    Cyclops attendait (contrat § 2.1). Un octet **ajouté** après le `M` de `:CM#` laisse un sync
    (`:CMx#`) ; un `M` **changé** non. C'est R15 (§ 6), d'après le crible de la fausse monture.
- *Détecte* : la relecture, et le classement par E (§ 4.3, R-explication) ; pour une autre
  commande, ce que R15 dit.
- *Fait* : une cible dans E est restaurée en T0 ; un sync collé à la trame suivante est vu à
  l'étape 5 ; une autre commande suit R15.
- *N'émet pas* : rien sur la seule foi d'une réponse.
- *Revient en* : la suite de la séquence.
- *Laisse* : la cible de l'autre client restaurée. Une altération de plus d'un octet est R8 ; une
  autre commande, R15.
- *Preuve* : `deg_s09_srl_chiffre_altere_accepte`, `deg_s09_diese_perdu_trame_collee`,
  `deg_s09_deux_points_perdu`, `deg_s09_lettre_change_de_coordonnee` ; E contre la carte, toutes les
  variantes d'un octet de `:SrL P#` et de `:SdL P#` pour trois P (le différentiel, la carte pour
  oracle) : `deg_s09_ensemble_e_contre_la_carte` ; une autre commande : les `deg_r15_…` (R15).

**S10 — Le `#` de l'ouverture fait répondre la carte.** Le tampon de la carte contenait un début de
trame laissé par une coupure (R1).
- *Source* : contrat § 2.6 ; F6.
- *Détecte* : les octets reçus après le `#` seul (§ 4.1, point 1), puis `:GXAS#` et `:GXAn#`.
- *Fait*, selon la réponse (F6) :
  - `N/A#` : un sync en attente vient d'être exécuté, sur la cible du moment, et il a démarré le
    suivi s'il était arrêté (F8). La position de la monture est inconnue. Cyclops demande un sync
    correctif (§ 4.5), que P11 permet ou non ;
  - `1` : une pose de cible, ou une commande d'alignement. Une cible posée est inconnue ; Cyclops la
    laisse, et elle sera la T0 de la prochaine séquence. Une commande d'alignement se voit à
    l'octet 100, à l'octet 1 bit 3 et à `:GXAn#`. Avec la marque de séance, la reprise du § 4.7
    décide ; sans marque, Cyclops n'y touche pas (R1) ;
  - `0` : une pose tronquée refusée, sans effet ; ou un goto `:MA#` lancé, que montre l'octet 0
    bit 1. Cyclops laisse le goto aller à son terme (jamais `:Q#`), et le journalise ;
  - un autre caractère : un `:MA#` refusé ; un `5` a abandonné le goto en cours d'un autre client
    (R1) ;
  - une valeur terminée par `#` : une lecture tronquée. Rien à faire.
- *N'émet pas* : aucune restauration d'une cible d'avant le redémarrage ; Cyclops ne la connaît plus.
- *Revient en* : la suite de l'ouverture.
- *Laisse* : R1.
- *Preuve* : `deg_s10_residu_cm_rejoue`, `deg_s10_residu_srl_tronque`, `deg_s10_residu_lecture`,
  `deg_s10_residu_ma_rejoue`, `deg_s10_residu_alignement` ; le correctif que le pointage demande
  sur un `N/A#` : `tenue_s10_residu_cm_demande_un_correctif` ; [carte 7] ; [essai D1].

**S11 — Redémarrage de la carte.** Panne d'alimentation, ou commande d'un autre client (S31).
- *Source* : contrat §§ 2.3, 7 ; F2, F4.
- *Détecte* : la ligne se tait 3,46 s au moins, 4,46 s pour un redémarrage commandé (F4), d'où une
  perte de session si Cyclops parlait. Sinon, l'étape 0 suivante passe, mais l'étape 1 montre l'état
  de redémarrage : la maison ou le parc, le suivi arrêté, une cible 0/0. La position a sauté sur la
  maison ou le parc depuis les lectures d'encadrement : P10 tombe ; parquée, P1 aussi.
- *Fait* : ouverture complète ; tout ce que Cyclops savait est effacé. Une séance de Cyclops en cours
  est perdue (§ 4.7, reprise ; R9).
- *N'émet pas* : aucune restauration de T0 : la carte a perdu la cible de tous ses clients, et la
  remettre serait agir sur un état que personne ne tient plus ; aucun sync correctif, suivi arrêté
  (P11) : un correctif en attente devient « recalage à refaire ». Seule une nouvelle demande de
  l'utilisateur, par une séquence initiale, synchronise la carte redémarrée.
- *Revient en* : Hors session, puis Prêt ou Lecture seule selon les hypothèses relues.
- *Laisse* : l'état de redémarrage (F4), le même que sans Cyclops.
- *Preuve* : `deg_s11_redemarrage_carte_hors_sequence`, `deg_s11_redemarrage_carte_en_sequence` ;
  [carte 5], [carte 6] ; [test `point_05_a_restart_silences_the_line_then_returns_the_reboot_state`].

**S12 — Version inattendue.**
- *Source* : H1 ; contrat § 4.1.
- *Détecte* : `:GVP#` ne répond pas `TeenAstro#`, ou `:GVN#` ne répond ni `1.6.11#` ni `1.6.12#`.
- *Fait* : arrête l'ouverture, journalise les deux réponses ; nouvelle ouverture toutes les
  `‹période de reprise›`. Une réponse altérée se corrige donc d'elle-même ; une vraie autre version
  garde Cyclops muet.
- *N'émet pas* : rien d'autre que `#`, `:GVP#`, `:GVN#` : sous une autre version, même la disposition
  de `:GXAS#` n'est pas établie.
- *Revient en* : Hors session, motif « version ».
- *Laisse* : rien n'a été posé.
- *Limite* : un autre binaire sous le même numéro passe (contrat H1).
- *Preuve* : `deg_s12_version_autre`, `deg_s12_nom_autre`, `deg_s12_version_tronquee`,
  `h1_accepte_1_6_11_et_1_6_12_seulement` (1.6.11 et 1.6.12 acceptées, 1.6.13 refusée).

**S13 — Ligne partagée ou bruitée.** H2 fausse : un autre appareil sur la ligne, ou du bruit.
- *Source* : H2 ; contrat § 2.3.
- *Détecte* : des octets inattendus et des réponses invalides répétés (S06, S07). Cyclops ne peut
  pas prouver H2 depuis le fil.
- *Fait* : ce que disent S05, S06 et S07 ; journalise le taux de réponses invalides.
- *N'émet pas* : aucune écriture hors d'une séquence complète.
- *Revient en* : Lecture seule (échecs répétés) ou Hors session.
- *Laisse* : comme S03 pour chaque séquence interrompue.
- *Preuve* : `deg_s13_ligne_bruitee`.

### 5.2 Les hypothèses

**S14 — Moteurs coupés.** H4 fausse. **Une monture qui n'est pas alt-az n'en est pas une** : le
type de monture est lu et publié, et ne bloque rien (contrat H3, #201).
- *Source* : H4 ; F2.
- *Détecte* : octet 5 bit 3 = 0, à l'ouverture ou à une étape 1. Par F2, ce changement suit
  toujours un redémarrage de la carte.
- *Fait* : Lecture seule ; relit `:GXAS#` toutes les `‹période de reprise›`. Une séquence en cours
  passe au chemin d'abandon.
- *N'émet pas* : aucune écriture, sauf la restauration d'une cible à Cyclops.
- *Revient en* : Lecture seule, motif « H4 », puis Prêt quand la relecture la montre vraie.
- *Laisse* : rien de posé, ou la cible restaurée.
- *Le type de monture* : un type qui n'est pas alt-az (octet 1 bits 4-6 ∉ {3, 4}) ne mène ni en
  Lecture seule, ni à un refus (`hypothesis_broken`) ; il est publié, avec son nom et ce qui n'y est
  vérifié qu'en alt-az. Ce qui ne tient qu'en alt-az se dit situation par situation : `:SXRd` sans
  compensation sur deux axes, S72 ; la montée d'OPM, § 4.6 ; la sémantique des décalages de
  vitesse, § 5.11.
- *Preuve* : `deg_s14_moteurs_coupes` ; une hypothèse rompue en cours de séquence, la restauration
  permise (contrat § 6.1) : `deg_s14_hypothese_rompue_en_sequence_restaure` ; pour le type de
  monture, `deg_s14_monture_allemande_publiee_sans_refus`.

**S15 — Réfraction du firmware activée.** H5 fausse.
- *Source* : H5 ; contrat § 4.3 ; `Command_SX.cpp:199-228`. `:SXrp` réinitialise aussi le modèle
  (`Command_SX.cpp:207-211`), ce qui se voit à l'octet 1 bit 3.
- *Détecte* : `:GXrg#` ou `:GXrt#` répond `y#`, à l'ouverture, à l'étape 0 ou à l'étape 8. Entre deux
  relectures, rien ne la montre (F3).
- *Fait* : à l'ouverture ou à l'étape 0 : aucune séquence ; Lecture seule ; relit les deux drapeaux
  toutes les `‹période de reprise›`. À l'étape 8 : R5.
- *N'émet pas* : aucun sync tant qu'un drapeau vaut `y`.
- *Revient en* : Lecture seule, motif « H5 », puis Prêt.
- *Laisse* : rien de posé ; à l'étape 8, R5.
- *Preuve* : `deg_s15_refraction_a_l_ouverture`, `deg_s15_refraction_pendant_sequence`.

**S16 — Recalage par codeurs.** H6 fausse.
- *Source* : H6 ; contrat § 4.4 ; F2, F3. Les codeurs ne s'activent qu'avec un redémarrage
  (`Command_SX.cpp:121-132`). En session, H6 ne tombe que codeurs déjà activés : par le push-to
  (`Command_E.cpp:115-133`), visible à l'octet 5 bit 2, ou par `:SXEO` (`Command_SX.cpp:139-151`),
  invisible.
- *Détecte* : P5 tombe (push-to) à n'importe quelle lecture ; `:GXEO#` ≠ `0#` à l'étape 0 ou 8.
- *Fait* : comme S15.
- *N'émet pas* : aucun sync tant que H6 est fausse.
- *Revient en* : Lecture seule, motif « H6 », puis Prêt. Par le push-to, c'est la vue de la session
  d'un fait que la conduite et la tenue voient aussi (§ 3.1, « Le push-to ») : la conduite passe en
  Push-to (son § 5, ligne 7a), la tenue lâche sa cible (S99) ; ce n'est pas une hypothèse rompue à
  signaler à l'utilisateur. Par `:SXEO`, c'est `hypothesis_broken`.
  *Remplace « Lecture seule, motif « H6 », puis Prêt » seul : le push-to est aussi un mode de la
  conduite et une suspension de la tenue (S99) [`plans/machine-etats.md` § 8].*
  *Remplace « que la conduite et la tenue voient aussi […] : choisi par l'utilisateur, il n'est pas
  une hypothèse rompue à lui signaler » : un push-to relu, d'où qu'il vienne, met la conduite en
  Push-to et lâche la cible ; la tenue ne le suspend plus [A 2026-10-24, `plans/machine-etats.md`
  § 9, E9].*
- *Laisse* : rien de posé ; à l'étape 8, R5.
- *Preuve* : `deg_s16_pushto_pendant_sequence`, `deg_s16_mode_recalage_change` ; à l'ouverture, et le
  push-to à toute lecture : `deg_s16_mode_recalage_a_l_ouverture`.

**S17 — L'heure de la carte saute.** H7 : un autre client, le pilote ASCOM à sa connexion, ou le GNSS
de la carte réécrit l'heure.
- *Source* : H7 ; contrat § 7 ; F5, F7.
- *Détecte* : R-horloge ; l'AD rapportée saute, la hauteur et l'azimut non (F5). Le GNSS n'agit
  qu'à la maison, une fois après le démarrage de la carte (F5) : sur une séquence qui part de la
  maison, suivi arrêté, il peut tomber pendant la séquence ; dans OPM, la montée a quitté la maison
  avant le sync, et il ne le peut plus (F7).
- *Fait* : avant l'écriture de `:CM#` : chemin d'abandon (la stabilité P10 est rompue). Entre
  l'étape 3 et l'étape 5 : verdict 5g, sync douteux, puis sync correctif (§ 4.5).
- *N'émet pas* : jamais l'heure (H7) ; aucun `:CM#` sur une séquence où l'horloge a sauté.
- *Revient en* : Prêt ; « recalage à refaire » si P11 manque.
- *Laisse* : la cible restaurée ; un sync douteux est remplacé par le correctif, ou signalé.
- *Preuve* : `deg_s17_heure_saute_avant_cm`, `deg_s17_heure_saute_apres_cm` ; R-horloge sur les
  lectures de la fenêtre d'encadrement (§ 4.2) : `deg_s17_heure_saute_pendant_la_pose` ; [essai D6] ;
  [test `point_10_sidereal_time_in_hundredths_drives_the_reported_ra_and_can_jump`].

**S18 — Le lieu change.** H7 : `:W0#` à `:W2#`, `:gs#`, ou `:St`/`:Sg` à la maison ou parqué.
- *Source* : contrat §§ 4.2, 7 ; `Command_W.cpp:11-25` ; `Command_GNSS.cpp:175-195` ;
  `Command_S.cpp:108-128, 261-294`.
- `:W`, `:gs#` et `:St` remettent le modèle à zéro, EEPROM comprise, et ramènent la monture à la
  maison : position qui saute, cible 0/0, suivi arrêté (`MountParkHomeController.cpp:281-306`) [test
  `point_08_home_reset_clears_target_and_tracking_and_is_refused_while_moving`]. Sauf si la monture
  bouge : alors la remise à la maison est refusée, et seuls le lieu et le modèle changent
  (`MountParkHomeController.cpp:283`). `:St` et `:Sg` ne passent qu'à la maison ou parqué. Parquée,
  P1 écarte la séquence ; à la maison, une séquence peut tourner (F7), et ils peuvent tomber
  pendant elle.
- *Détecte* : la position qui saute, l'octet 1 bit 3, la cible 0/0, « à la maison » ; le lieu relu à
  l'étape 0 ou 8 qui diffère.
- *Fait* : avant `:CM#` : chemin d'abandon. Si la remise à la maison tombe entre les étapes 3 et 4,
  `:CM#` synchronise sur la cible 0/0 : c'est R6. Après `:CM#` : le sync est défait par la remise à
  la maison ; la cible 0/0 n'est pas à Cyclops, il ne la restaure pas. Lieu changé à l'étape 8 :
  sync déclassé en douteux, et sync correctif (§ 4.5).
- *N'émet pas* : jamais le lieu (H7) ; aucune restauration d'une cible remise à 0/0 par un autre ;
  aucun sync correctif sur le suivi que la remise à la maison a arrêté (P11).
- *Revient en* : Prêt, avec « recalage à refaire » : la remise à la maison a arrêté le suivi, et seule
  une nouvelle demande de l'utilisateur synchronise de nouveau. Le modèle effacé, OPM prendra le
  chemin de la construction.
- *Laisse* : la monture telle que l'autre client l'a remise.
- *Preuve* : `deg_s18_changement_de_site`, `deg_s18_changement_de_site_en_mouvement`,
  `deg_s18_lieu_change_a_la_maison_pendant_sequence` (point 3) ; le site relayé relu par la liaison
  (1c) : `deg_s18_site_relaye_relu`.

**S19 — Séance `:AA#` ouverte par un autre client.** H8 fausse.
- *Source* : H8 ; contrat §§ 4.7, 6.2 ; `Command_A.cpp:334-344` ; `Command_C.cpp:26-44`.
- `:AA#` remet le modèle à zéro, EEPROM comprise, et ramène la monture à la maison, ce qui arrête le
  suivi. Ensuite, la séance est invisible jusqu'à ce qu'un sync l'alimente. Un sync correctif attend
  P11 ; mais une séquence initiale, sur une demande de l'utilisateur, peut alors devenir la première
  étoile de la séance, même suivi arrêté.
- Une séance d'OPM de Cyclops ne ferme pas une séance `:AA#` (contrat H8) : elle reste ouverte après
  la construction, et absorbe le sync suivant.
- *Détecte* : octet 99 = 1 à une étape 1 (une référence prise : P8 bloque) ; ou octet 99 passé de 0 à
  1 à l'étape 5 (le sync de Cyclops est devenu la première étoile).
- *Fait* : verdict 5a, R4.
- *N'émet pas* : aucun sync tant que l'octet 99 vaut 1 ; jamais `:AB#` hors de sa propre séance
  (contrat § 8).
- *Revient en* : Lecture seule, motif « séance d'alignement », levé quand l'octet 99 revient à 0.
- *Laisse* : R4.
- *Preuve* : `deg_s19_seance_aa_absorbe_un_sync`, `deg_s19_reference_prise_bloque` (point 3) ;
  [essai D4] ; [test `point_08_an_open_aa_session_absorbs_the_next_two_syncs`] ; la séance relayée,
  qui suspend les syncs du pointage jusqu'à sa fermeture relue (1c) :
  `deg_s19_seance_aa_relayee_suspend_les_syncs`.

### 5.3 Un autre client

Vu de la carte, Cyclops est un client comme un autre, et le dernier qui écrit gagne (contrat § 7).
Pour chaque action, ce qui compte est la fenêtre de la séquence où elle tombe.

**S20 — Un autre client pose une cible.** `:Sr`, `:Sd`, `:SrL`, `:SdL`, ou la cible enregistrée par
`:CU#`, `:MU#`.
- *Source* : contrat §§ 4.5, 6.2, 7 ; `Command_C.cpp:63-64`.
- *Détecte et fait*, selon la fenêtre :

  | Elle tombe | Ce que Cyclops voit | Ce qu'il fait |
  |---|---|---|
  | avant l'étape 1 | rien : c'est T0 | séquence normale |
  | entre l'étape 1 et la fin de l'étape 2 | rien, ou une cible mêlée | R2 (fenêtre de prise) |
  | entre l'étape 2 et l'étape 3 | une cible à un autre client | abandon sans y toucher |
  | entre l'étape 3 et l'étape 4 | 5c : position = cette cible | sync correctif (§ 4.5) ; aucune restauration |
  | entre l'étape 4 et l'étape 5 | 5d | aucune restauration |
  | entre l'étape 5 et la fin de l'étape 6 | rien | R2 (fenêtre de restauration) |
  | entre l'étape 6 et l'étape 7 | une cible à un autre client | n'y touche plus |

- *N'émet pas* : jamais de restauration sur une cible à un autre client.
- *Revient en* : Prêt.
- *Laisse* : la cible la plus récente de l'autre client, sauf dans les fenêtres de R2.
- *Preuve* : un test par ligne du tableau, dans son ordre :
  `deg_s20_cible_autre_client_fenetre_avant_etape_1`, `deg_s20_cible_autre_client_fenetre_prise`,
  `deg_s20_cible_autre_client_fenetre_entre_etapes_2_et_3`,
  `deg_s20_cible_autre_client_fenetre_entre_etapes_3_et_4`,
  `deg_s20_cible_autre_client_fenetre_entre_etapes_4_et_5`,
  `deg_s20_cible_autre_client_fenetre_restauration`,
  `deg_s20_cible_autre_client_fenetre_entre_etapes_6_et_7` ; l'autre client agit au passage d'une
  trame de la séquence (§ 7, point 14).

**S21 — Un autre client synchronise.** `:CM#`, `:CS#`, `:CA#`, `:CU#`.
- *Source* : contrat § 7 ; `Command_C.cpp:9-80`.
- *Détecte* : la position rapportée saute sans goto. Avant l'étape 3, P10 tombe.
- *Fait* : avant l'étape 3 : chemin d'abandon. Entre l'étape 3 et l'étape 4 : rien n'est visible,
  R6. Entre l'étape 4 et l'étape 5 : verdict 5i, inconnu, restauration ; Cyclops ne rejoue pas ce
  sync pour défaire celui de l'autre.
- *N'émet pas* : aucun sync sur une résolution dont la pose précède le saut.
- *Revient en* : Prêt.
- *Laisse* : le sync de l'autre client, sauf dans la fenêtre de R6.
- *Preuve* : `deg_s21_sync_autre_avant_sequence`, `deg_s21_sync_autre_apres_cm` ; l'encadrement
  (§ 4.2) : `deg_s21_sync_autre_entre_les_lectures_d_encadrement`,
  `deg_s21_pose_non_encadree_refusee`.

**S22 — Un autre client lance un goto, ou l'arrête.** `:MS#`, `:MA#`, `:MU#`, `:MF#`, `:hC#`, `:hP#` ;
`:Q#`.
- *Source* : contrat §§ 4.7, 4.8, 7 ; `Command_Q.cpp:9-19`.
- *Détecte* : P2 tombe ; un goto fini entre deux lectures, ou arrêté par `:Q#`, se voit à P10.
- *Fait* : avant l'étape 4 : chemin d'abandon. Entre l'étape 3 et l'étape 4 : `:CM#` est refusé sans
  réponse, verdict 5h. Un goto de l'autre client lancé sans reposer sa cible, pendant que la cible
  est P, va vers P, soit à peu près la position courante [I].
- *N'émet pas* : aucun sync tant que P2 ou P10 tombe ; jamais `:Q#` (contrat § 8).
- *Revient en* : Prêt.
- *Laisse* : le goto de l'autre client, intact.
- *Preuve* : `deg_s22_goto_autre_pendant_sequence`, `deg_s22_goto_court_entre_deux_lectures`.

**S23 — Le suivi s'arrête.** Un autre client (`:Td#`, `:ST0#`), ou la sécurité de la carte.
- *Source* : contrat § 7 ; F8 ; P10, P11.
- *Détecte* : l'octet 0 bit 0 passe à 0. Entre les lectures comparées d'une séquence, P10 tombe (le
  suivi n'est plus le même) ; au moment d'un sync correctif, P11 tombe.
- *Fait* :
  - séquence en cours, arrêt avant l'étape 3 : chemin d'abandon ;
  - entre l'étape 3 et l'étape 4 : le `:CM#` de Cyclops relance le suivi : R6 ;
  - sync correctif demandé, suivi arrêté : aucune correction ; « recalage à refaire » (§ 4.5).
- *N'émet pas* : aucun sync correctif suivi arrêté ; aucune séquence initiale sans une nouvelle
  demande de l'utilisateur.
- *Revient en* : Prêt, avec « recalage à refaire » si une correction attendait.
- *Laisse* : le suivi arrêté, comme l'a voulu l'autre client ou la sécurité.
- *Preuve* : `deg_s23_suivi_arrete_bloque_correctif`, `deg_s23_suivi_arrete_pendant_sequence`,
  `deg_s23_securite_arrete_suivi`.

**S24 — Un autre client change la vitesse de suivi.** `:TQ#`, `:TS#`, `:TL#`, `:TT#`, `:TR#`, `:T+#`,
`:T-#`, `:ST…#`, `:SXRh`, `:SXRr`, `:SXRd`.
- *Source* : contrat §§ 4.9, 4.10, 7. Le sync ne touche pas aux vitesses (`Command_C.cpp:45-57`).
- *Détecte* : une vitesse autre que sidérale fait dériver la position rapportée ; au-delà de
  `‹tolérance stabilité›`, P10 tombe.
- *Fait* : rien de particulier ; P10 décide.
- *N'émet pas* : rien qui touche aux vitesses : ce que la tenue fait d'une vitesse changée est S75 et
  S76.
- *Revient en* : Prêt.
- *Laisse* : les vitesses de l'autre client, intactes.
- *Preuve* : `deg_s24_vitesse_lunaire_sync`, `deg_s24_vitesse_forte_bloque` ; un décalage de vitesse
  non nul dans la fenêtre, refusé même sous `‹tolérance stabilité›` (§ 4.2) :
  `deg_s24_decalage_de_vitesse_dans_la_fenetre_refuse`.

**S25 — Un autre client guide, bouge un axe ou lance une spirale.** `:Mg…#`, `:Me#`, `:Mw#`, `:Mn#`,
`:Ms#`, `:M1…#`, `:M2…#`, ST4, `:M@…#`.
- *Source* : contrat §§ 4.7, 7 ; P4.
- *Détecte* : P3 ou P4 tombe.
- *Fait* : aucun sync ; entre l'étape 3 et l'étape 4, `:CM#` est refusé, verdict 5h.
- *N'émet pas* : aucun sync en mouvement.
- *Revient en* : Prêt.
- *Laisse* : le mouvement de l'autre client, intact.
- *Preuve* : `deg_s25_guidage_autre`, `deg_s25_spirale_premier_tour` ; [test
  `point_08_the_spiral_flag_and_home_cleared_by_tracking`].

**S26 — Un autre client parque, ramène à la maison, ou remet le modèle à zéro.** `:hP#`, `:hC#`,
`:hF#`, `:hO#`, `:hR#` ; `:AC#`, `:AB#` ; `:$X#` et les réglages moteur.
- *Source* : contrat § 7 ; `Command_h.cpp:12-67` ; `Command_A.cpp:334-356` ;
  `Command_dollar.cpp:22-27` ; `EEPROM.cpp:446-449`.
- *Détecte* : P1 tombe (parc), « à la maison » (octet 0 bit 6), la position saute (P10), la cible
  passe à 0/0, le suivi s'arrête, l'octet 1 bit 3 change.
- *Fait* : avant `:CM#` : chemin d'abandon. Entre l'étape 3 et l'étape 4, une remise à la maison met
  la cible à 0/0, et `:CM#` synchronise dessus : R6. Après `:CM#` : verdict 5c, 5e ou 5g selon la
  relecture. Aucune restauration d'une cible remise à 0/0.
- *N'émet pas* : aucun sync parqué ; aucun sync correctif sur le suivi qu'une remise à la maison a
  arrêté (P11).
- *Revient en* : Prêt, avec « recalage à refaire » si une correction attendait. Un modèle remis à zéro
  fait prendre à OPM le chemin de la construction.
- *Laisse* : la monture telle que l'autre l'a remise.
- *Preuve* : `deg_s26_parc_pendant_sequence`, `deg_s26_maison_apres_cm`,
  `deg_s26_modele_remis_a_zero` ; [test
  `point_08_home_reset_clears_target_and_tracking_and_is_refused_while_moving`].

**S27 — Un autre client ouvre une séance d'alignement par étoiles.** `:A0…#`, `:A*…#`, `:A1#` à
`:A9#`, `:AP#`.
- *Source* : `Command_A.cpp:164-175, 203-226, 259-312`.
- *Détecte* : P8 : octet 100 bits 0-4 ≠ 0 (phase et numéro d'étoile), ou octet 99 = 1.
- *Fait* : aucun sync jusqu'à la fin de la séance ; aucune séance d'OPM (§ 4.6, point 3).
- *N'émet pas* : aucun sync entre deux étoiles ; jamais `:AB#` sur cette séance (contrat § 8).
- *Revient en* : Lecture seule, motif « séance d'alignement », puis Prêt quand l'octet 100 bits 0-4
  et l'octet 99 reviennent à 0 (`Command_A.cpp:120-123, 340-341, 350-351`).
  *Remplace « Prêt ; la précondition se lève quand […] » : la table des motifs de Lecture seule
  (§ 3.1) fait foi, projection de ce que la liaison publie et refuse (E12-1), comme le § 4.6 (point
  3) [décision de l'architecte, 2026-10-24].*
- *Laisse* : la séance de l'autre client, intacte.
- *Preuve* : `deg_s27_seance_etoiles_bloque` ; [essai D7] ; [test
  `point_08_a_star_session_shows_its_phase_and_star_in_byte_100`].

**S28 — Un autre client demande un côté de pilier.** `:SmE#`, `:SmW#`.
- *Source* : contrat § 4.7 ; `Command_S.cpp:189-211` ; `Command_C.cpp:14-19`.
- *Détecte* : rien avant ; l'octet 0 bit 7 changé à l'étape 5.
- *Fait* : verdict 5b, R4.
- *N'émet pas* : aucun sync correctif : il garderait le côté courant, donc le mauvais
  (`Command_C.cpp:14`) ; jamais `:Sm…#` (contrat § 8).
- *Revient en* : Lecture seule, motif « côté de pilier », levé quand l'octet 0 bit 7 reprend la
  valeur d'avant le sync, ou à une nouvelle ouverture : la liaison suspend les syncs, cause
  `pier_side`, et refuse `mount.sync` (`pier_side`) jusque-là, même à un pointage relancé (§ 3.1).
- *Laisse* : R4.
- *Preuve* : `deg_s28_cote_de_pilier_consomme`, `deg_s28_syncs_suspendus_jusqu_au_retour_du_cote` ;
  [essai D3] ; [test `point_08_a_side_request_is_invisible_then_consumed_by_cyclops_sync`].

**S29 — Un autre client change les hauteurs limites.** `:Sh…#`, `:So…#`.
- *Source* : `Command_S.cpp:143-158, 218-232` ; F3.
- *Détecte* : rien directement ; l'effet se voit après un sync (S36), ou à la maison (F9).
- *Fait* : S36.
- *N'émet pas* : jamais ces commandes (contrat § 8).
- *Revient en* : Prêt.
- *Laisse* : S36.
- *Preuve* : celle de S36.

**S30 — Ce qu'un autre client fait sans effet sur le sync.** `:U#` (aucune trame de Cyclops n'en
dépend, `:Sz` et `:Sa` compris sous leur forme canonique), `:SBn#` sur l'USB (ne touche que l'USB),
`:SG…#` (décalage horaire, sans effet sur l'UTC ni sur le temps sidéral), toutes les lectures.
`:GXAS#` venu d'ailleurs fait avancer la phase d'alignement rapportée, sans effet sur la commande
(contrat § 5.1). Une commande focuser retarde les réponses : S04.
- *Source* : contrat §§ 4.11, 7 ; `Command_S.cpp:129-142` ; `Site.hpp:87-93`.
- *Fait* : rien.
- *Preuve* : `deg_s30_precision_basculee` ; [test
  `sz_sa_canonical_form_reads_the_same_in_both_precisions`].

**S31 — Un autre client fait redémarrer la carte.** `:$!#`, `:S!n#`, `:SXEE`, `:SXME`, `:SXOI`.
- *Source* : contrat § 7 ; F2 ; `Command_dollar.cpp:17-21`.
- C'est S11. Ces commandes sont aussi les seules qui changent H3, H4 ou l'activation des codeurs : la
  réouverture les relit.
- *Preuve* : `deg_s31_redemarrage_commande_change_le_type`.

### 5.4 Cyclops lui-même

**S32 — Cyclops redémarre hors séquence.**
- *Source* : D5 ; contrat § 2.6.
- *Détecte* : son propre démarrage.
- *Fait* : ouverture (§ 4.1). Hors séquence et hors séance, Cyclops n'écrit que des lectures, dont
  le résidu est sans effet (contrat § 2.6, dernière ligne du tableau). Une marque de séance trouvée
  au démarrage est S48.
- *N'émet pas* : rien avant l'ouverture.
- *Revient en* : Hors session, puis Prêt.
- *Laisse* : rien de posé.
- *Preuve* : `deg_s32_redemarrage_cyclops_hors_sequence`.

**S33 — Cyclops redémarre en séquence.** Coupure du Pi, plantage, chien de garde.
- *Source* : contrat § 2.6 ; R1, R3.
- Selon l'instant :
  - avant l'étape 2 : rien n'a été posé ;
  - de l'étape 2 à la fin de l'étape 7 : la cible est à Cyclops et T0 est perdu (R3) ; si la coupure
    tombe au milieu d'une trame, R1 s'y ajoute ;
  - après `:CM#` : le sync peut être fait sans avoir été relu.
- **Un plantage du processus ne tronque pas une trame**, une coupure d'alimentation si : les octets
  déjà confiés au noyau partent quand même [I : le pilote de terminal vide son tampon d'émission à la
  fermeture, sauf demande contraire]. **Cyclops ne vide donc jamais son tampon d'émission**, ni à
  l'ouverture du port ni à sa fermeture.
- *Détecte* : rien de la séquence perdue, sauf la trace d'un résidu au `#` de l'ouverture (S10).
- *Fait* : ouverture ; la cible trouvée est celle qu'il préservera à la prochaine séquence.
- *N'émet pas* : aucune restauration : il ne connaît plus T0.
- *Revient en* : Hors session, puis Prêt.
- *Laisse* : R3, et R1 s'il y a eu coupure en pleine trame.
- **La liaison seule relancée** (un plantage du processus, que le superviseur relance) n'est plus
  ce cas : la marque « sync en vol », sous `/run`, lui fait reprendre la séquence à son ouverture
  (§ 4.4). Reste le Pi qui redémarre : R3.
- *Preuve* : `deg_s33_redemarrage_cyclops_a_chaque_etape` (la liaison arrêtée avant chaque échange,
  puis relancée sans `/run` ; point 3), `deg_s33_liaison_relancee_restaure_t0_par_la_marque` ;
  [essai D1], [essai D8]. La part de la liaison, qui ne vide
  jamais son tampon d'émission : `deg_s33_tampon_d_emission_jamais_vide`, **sur un pseudo-terminal** —
  la ligne de la fausse monture vit dans le processus du test et n'a pas de tampon du noyau : elle
  ne peut pas montrer ce qu'une fermeture ou une ouverture du port en ferait.

**S34 — Cyclops se fige hors séquence.**
- *Source* : contrat § 2.3 : sans Cyclops, la carte ne voit qu'une ligne muette. Dans ce périmètre,
  Cyclops n'a laissé ni décalage de vitesse, ni mouvement qu'il pilote : une montée en cours va à
  son terme sans lui. Pendant une tenue, c'est S83.
- *Détecte* : à la reprise, l'horloge monotone montre la durée du gel.
- *Fait* : rien de ce qu'il savait n'est tenu pour actuel ; la prochaine séquence repart de l'étape 0.
- *N'émet pas* : aucune écriture fondée sur une lecture d'avant le gel.
- *Revient en* : Prêt.
- *Laisse* : rien de posé.
- *Preuve* : `deg_s34_gel_hors_sequence`.

**S35 — Cyclops se fige en séquence.**
- *Source* : R-fraîcheur, R-durée.
- Selon l'instant :
  - gel entre une lecture et le contrôle de fraîcheur : le contrôle le voit ; chemin d'abandon ;
  - gel entre le contrôle et l'écriture : l'écriture part en retard sur un état périmé, R7 ; pour
    une pose de cible, R2.
- *Détecte* : R-fraîcheur au retour de l'appel d'écriture ; R-horloge à la lecture suivante.
- *Fait* : chemin d'abandon ; un `:CM#` écrit sur un état périmé donne le verdict 5g et un sync
  correctif (§ 4.5).
- *N'émet pas* : aucune nouvelle écriture fondée sur une lecture périmée.
- *Revient en* : Prêt.
- *Laisse* : la cible restaurée si elle est encore à Cyclops ; R2 et R7 sinon.
- *Preuve* : `deg_s35_gel_avant_cm`, `deg_s35_gel_avant_restauration`.

### 5.5 Ce que le sync révèle

**S36 — Le sync met la monture hors de ses limites.** P, vraie position du tube, est au-delà d'une
limite d'axe ou de hauteur.
- *Source* : F8 ; contrat § 4.7 ; `MountQueriesTracking.cpp:276-293, 386-398`.
- *Détecte*, selon le suivi au moment du sync (F8) :
  - **suivi arrêté, que le sync démarre** (une séquence initiale ; le recalage d'OPM) : une limite
    d'axe lève son erreur (octet 4 = 4 ou 5) **dès l'étape 5**, suivi actif ; l'arrêt du suivi vient à
    la fin de la grâce. Pour la hauteur, rien jusqu'à la fin de la grâce ; l'étape 9, au bout de
    `‹surveillance›`, voit l'octet 4 = 2 et le suivi arrêté ;
  - **suivi actif** (un sync correctif, ou une séquence initiale sur un suivi qui tournait) : pas de
    grâce. Une limite d'axe arrête le suivi et lève son erreur au tour de boucle suivant, vus dès
    l'étape 5. La hauteur, en environ 0,25 s : à l'étape 5 ou à l'étape 9, au bout de
    `‹surveillance suivi actif›`.
- *Fait* : journalise, et signale la limite à l'utilisateur. Le sync reste fait : la position relue
  est celle que la résolution a donnée. La restauration de la cible a lieu comme pour tout sync fait.
  Plus de sync tant que P7 tombe ; l'erreur retombe d'elle-même si la position revient dans ses
  limites (F8), et le suivi reste arrêté, ce qui écarte encore le sync correctif (P11).
- *N'émet pas* : aucun sync qui relancerait le suivi ; aucun `:Td#` pour devancer la sécurité (hors
  du jeu fermé).
- *Revient en* : Prêt (préconditions non remplies).
- *Laisse* : la sécurité de la carte qui agit sur la vraie position. [I] C'est mieux que sans
  Cyclops : la monture était déjà au-delà de sa limite sans le savoir. Quand le sync a démarré le
  suivi, celui-ci tourne au plus les 10 s de la grâce au-delà de la limite, soit au plus 2,5′ de
  mouvement à la vitesse sidérale : c'est l'effet du démarrage que l'utilisateur a demandé, le même
  que pour tout démarrage du suivi par n'importe quel client (F8). Sans grâce, la carte l'arrête en
  environ 0,25 s.
- *Preuve* : `deg_s36_sync_hors_limite`, `deg_s36_sync_hors_limite_suivi_actif`,
  `deg_s36_limite_d_axe_vue_a_l_etape_5`, l'étape 9 publiée : `deg_s36_surveillance_publiee_a_l_echeance` ;
  [essai D5] ; [test
  `f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking`], [test
  `f8_from_a_stopped_tracking_the_altitude_check_waits_10_s`], [test
  `s36_an_axis_limit_raises_its_error_even_during_the_grace`].

**S37 — La relecture du sync manque la tolérance, de façon répétée.** Résidu de position plus grand
que `‹tolérance sync›`, par exemple près du zénith.
- *Source* : contrat § 4.7 [carte 11].
- *Détecte* : verdict 5i répété sans autre cause visible.
- *Fait* : chaque séquence finit en inconnu, avec restauration ; après `‹N séquences›`, suspension
  (S05).
- *N'émet pas* : aucun sync supplémentaire pour « rattraper » l'écart.
- *Revient en* : Lecture seule, motif « échecs répétés », puis Prêt.
- *Laisse* : chaque sync fait (inconnu), sans dommage pour la cible de l'autre client.
- *Preuve* : `deg_s37_tolerance_sync_manquee` ; [carte 11].

### 5.6 OPM : le tronc et la montée

**S38 — L'état de départ ne permet pas OPM.** Le tronc trouve la monture parquée, en goto, en
guidage, en spirale, en erreur, une hypothèse fausse, ou une séance par étoiles d'un autre client.
- *Source* : contrat § 6.5, étape 2 ; F9 ; § 4.6.
- *Détecte* : la lecture d'avant tout mouvement (§ 4.6, point 3) : P1 à P5, P7, l'octet 100. Une
  monture qui démarrait parquée au parc sous l'altitude minimale se lit à la maison au bout de
  10 s, alors que le tube est au parc (F9) [I] : rien ne le distingue sur le fil, et la montée part
  de la hauteur relue, celle de la maison.
- *Fait* : OPM n'a pas lieu ; Cyclops signale le motif. Une hypothèse fausse ou une séance d'un autre
  client mènent en Lecture seule avec leur motif (S14 à S16, S27).
- *N'émet pas* : aucune trame d'écriture : ni `:Sz`, ni `:Sa`, ni `:MA#` ; jamais `:hR#`, `:Q#` ni
  `:AB#` pour se faire un état de départ (contrat § 8).
- *Revient en* : Prêt, ou Lecture seule avec son motif.
- *Laisse* : rien de posé.
- *Preuve* : `deg_s38_depart_parque`, `deg_s38_depart_en_goto`, `deg_s38_seance_d_un_autre_client`.

**S39 — La montée est refusée.** `:Sz` ou `:Sa` ne répondent pas `1`, ou `:MA#` ne répond pas `0`.
- *Source* : contrat §§ 4.8, 4.11, 4.12, H10 ; F9.
- *Détecte* :
  - un `0` à `:Sz` ou `:Sa` : une réponse invalide (S07) ;
  - un refus de `:MA#` : son code, dans la table du contrat § 4.8. `1` à la maison dit que H10 est
    fausse : la sécurité a remis la cible en hauteur-azimut à 0/0, sous l'horizon (F9) [test
    `h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused`] ; ailleurs, `1`, `8` ou `6`
    disent que le point visé sort des limites de hauteur ou d'axe. `4` (parquée), `5` (un goto en
    cours), `7` (un guidage) disent qu'un autre client a agi depuis la lecture fraîche (R11). `;`
    (moteurs désactivés) dit que H4 est tombée ; `<`, `>`, `?`, une erreur de la monture.
- *Fait* : D4 ; puis le chemin d'abandon du tronc (§ 4.6) : rien n'a été posé hormis la cible en
  hauteur-azimut. H10 fausse est signalée à l'utilisateur : rien de ce que Cyclops pose à la maison
  ne tient (contrat H10), et OPM ne peut pas partir de là.
- *N'émet pas* : aucun `:MA#` renvoyé sur un refus ; aucun `:MA#` tant que la relecture montre un
  goto (contrat § 8).
- *Revient en* : Prêt.
- *Laisse* : la cible en hauteur-azimut de Cyclops (R10). Un refus `5` a abandonné le goto de l'autre
  client (R11).
- *Preuve* : `deg_s39_montee_maison_sous_altitude_minimale`, `deg_s39_montee_refusee_goto_autre`,
  `deg_s39_sa_repond_zero` ; [test `h10_a_climb_from_a_home_below_the_minimum_altitude_is_refused`].

**S40 — L'arrivée de la montée n'est pas le point visé.** La hauteur-azimut relue à la fin du goto
s'écarte de (a, h + 45°) de plus que `‹tolérance montée›`, ou le goto n'a pas fini dans
`‹durée max d'un goto›`.
- *Source* : contrat §§ 4.11, 4.12, 6.5 étape 5 ; H10.
- *Détecte* : la relecture d'arrivée (§ 4.6, point 6). Causes : une trame `:Sz` ou `:Sa` altérée mais
  acceptée, une cible en hauteur-azimut remplacée par un autre client entre sa pose et `:MA#`, un
  goto que la course de H10 a fait partir puis arrêter [I : contrat H10], un goto arrêté par un autre
  client.
- *Fait* : si aucun goto ni guidage n'est en cours, Cyclops repose (a, h + 45°) et relance `:MA#`,
  sur une lecture fraîche, au plus `‹N montées›` fois en tout pour ce point. Au-delà, ou si le goto
  ne finit pas, le chemin d'abandon du tronc, et le signale.
- *N'émet pas* : jamais une montée calculée sur une hauteur relue après un mouvement : elle viserait
  45° au-dessus d'un point déjà monté (§ 9, point 12) ; jamais `:Q#`.
- *Revient en* : Prêt, ou la suite du tronc si la montée refaite arrive.
- *Laisse* : le tube où le goto l'a laissé, suivi arrêté ; R10.
- *Preuve* : `deg_s40_arrivee_hors_tolerance_refaite`, `deg_s40_arrivee_hors_tolerance_abandon`,
  `deg_s40_goto_sans_fin` ; [essai D9].

**S41 — Un autre client agit pendant la montée.** Un goto (`:MS#`, `:MA#`, `:MU#`, `:hP#`…), un arrêt
(`:Q#`), un guidage, une cible en hauteur-azimut (`:Sz`, `:Sa`), un sync.
- *Source* : contrat §§ 4.8, 4.11, 4.12, 7.
- *Détecte* : un goto demandé pendant la montée remet l'état de goto à « aucun » (contrat § 4.8) : la
  relecture montre la fin du goto loin du point visé, ou le goto de l'autre client ; un guidage, à
  l'octet 3 bits 5-7 ; un sync, à la position qui saute sans goto.
- *Fait* : le chemin d'abandon du tronc, signalé : la montée ne se refait pas tant qu'un autre client
  pilote la monture.
- *N'émet pas* : aucun `:MA#` sur le goto ou le guidage de l'autre ; jamais `:Q#`.
- *Revient en* : Prêt.
- *Laisse* : le mouvement de l'autre client, intact ; R10, R11.
- *Preuve* : `deg_s41_goto_autre_pendant_montee`, `deg_s41_guidage_autre_pendant_montee`.

**S42 — La session est perdue pendant la montée.**
- *Source* : D4 ; contrat § 4.12 : un goto accepté se poursuit sans Cyclops.
- *Détecte* : comme S02, entre `:Sz` et la fin de l'arrivée.
- *Fait* : perte de session ; Cyclops garde (a, h + 45°) et le nombre de `:MA#` lancés. À la
  réouverture :
  - la carte a redémarré (F4) : le tronc est abandonné, signalé ; l'utilisateur relance OPM ;
  - un goto est en cours : Cyclops attend son arrivée, dans ce qui reste de `‹durée max d'un goto›`,
    puis la juge (§ 4.6, point 6) ;
  - aucun goto : la position relue dit si la montée a eu lieu. Arrivée : la suite du tronc. Pas
    partie : S40.
- *N'émet pas* : aucun `:MA#` renvoyé avant qu'un `:GXAS#` valide ait montré qu'aucun goto n'est en
  cours (D4).
- *Revient en* : Hors session, puis la suite du tronc ou Prêt.
- *Laisse* : le tube où la montée l'a mené.
- *Preuve* : `deg_s42_perte_de_session_pendant_montee`.

**S43 — L'heure ou le lieu changent pendant le tronc.**
- *Source* : F5, F7 ; contrat H7 et § 6.5, étape 2.
- *Détecte* : R-horloge entre la lecture d'avant tout mouvement et les lectures suivantes du tronc ;
  le lieu relu à l'étape 0 de la séquence qui suit. À la maison, la mise à l'heure GNSS de la carte
  peut tomber juste après la lecture de Cyclops ; la montée quitte la maison, et après elle le GNSS
  n'agit plus (F7).
- *Fait* : OPM est abandonné, signalé : l'heure et le lieu que Cyclops a lus ne sont plus ceux de la
  carte. La demande suivante refait le tronc, qui les relit et les publie.
- *N'émet pas* : jamais l'heure ni le lieu (H7).
- *Revient en* : Prêt.
- *Laisse* : rien de posé hormis la montée faite ; R10.
- *Preuve* : `deg_s43_heure_saute_pendant_tronc`.

### 5.7 OPM : la séance d'alignement

**S44 — Une étape de la séance échoue.** Une réponse qui manque et que la relecture ne rattrape pas,
une phase ou une étoile relue qui n'est pas l'attendue, un échec de résolution, une hypothèse qui
tombe, une acceptation refusée.
- *Source* : contrat §§ 4.13 à 4.17, 6.6 ; § 4.7.
- *Détecte* : les relectures du contrat § 6.6 ; l'acceptation du contrat § 4.17 : la séance close,
  `:GXAn#` = n, `:GXAr#` fini et au plus `‹RMS max›`, `:GXAf#` = `-PI#`.
- *Fait* : l'interruption (§ 4.7) : `:AB#`, relu, la marque effacée, « monture sans modèle ». Un
  ajustement final en échec masqué, qui déclare valide un modèle à deux étoiles (contrat § 4.17),
  n'arrive pas à n ≥ 4 sauf par un RMS non fini : l'acceptation le refuse, et `:AW#` ne part pas.
- *N'émet pas* : aucun `:A<k>#` renvoyé ; aucun `:AW#` sur un modèle que l'acceptation n'a pas jugé,
  ni sur le seul octet 1 bit 3 ; aucun `:A<k>#` ni `:AW#` après l'abandon (contrat § 6.6).
- *Revient en* : Prêt.
- *Laisse* : la monture sans modèle (R9) ; le suivi démarré par l'ouverture continue (contrat § 4.15),
  comme l'utilisateur l'a demandé (G4).
- *Preuve* : `deg_s44_a0_sans_reponse`, `deg_s44_etoile_sans_reponse_entree`,
  `deg_s44_etoile_sans_reponse_perdue`, `deg_s44_acceptation_rms_trop_grand`,
  `deg_s44_acceptation_termes_incomplets`, `deg_s44_rms_non_fini` ; [test
  `the_a0_session_closes_on_a_valid_model`], [test `a0_and_ab_erase_the_saved_model`].

**S45 — Une étoile étrangère.** Un autre client envoie `:A<k>#` dans la séance de Cyclops, ou pose
une cible entre la relecture de P_k et `:A<k>#`.
- *Source* : contrat §§ 4.14, 7.
- *Détecte* : `:GXAn#` plus grand que le compte de Cyclops, ou l'étoile relue de l'octet 100 en
  avance. Une cible remplacée dans la fenêtre d'un échange avant `:A<k>#` ne se voit pas : l'étoile
  enregistrée est la cible de l'autre (R11) ; si elle est loin du tube, l'acceptation la refuse par
  le RMS.
- *Fait* : l'interruption (§ 4.7).
- *N'émet pas* : aucune étoile « de rattrapage » ; aucun `:AW#`.
- *Revient en* : Prêt.
- *Laisse* : R9.
- *Preuve* : `deg_s45_etoile_etrangere`, `deg_s45_cible_remplacee_avant_etoile`.

**S46 — Un autre client fait un goto ou guide pendant la séance.** Ou il la ferme, l'abandonne, ou en
ouvre une autre par-dessus.
- *Source* : contrat §§ 4.13 à 4.15, 6.6, 7.
- *Détecte* : P2, P3 à la lecture fraîche d'avant chaque commande ; la phase et l'étoile de l'octet
  100, `:GXAn#`, l'octet 1 bit 3. Une séance close, abandonnée ou remplacée par un autre se voit à
  ces mêmes champs.
- *Fait* : un goto ou un guidage d'un autre client : l'interruption (§ 4.7), contrat § 6.6. Sauf le
  guidage « boutons » de la première mise en service, attendu (S49). Une séance qui n'est plus celle
  de Cyclops : il n'y touche pas, efface sa marque, et P8 décide (S27).
- *N'émet pas* : aucune commande d'alignement tant qu'un goto ou un guidage est relu ; jamais `:AB#`
  sur une séance qui n'est plus la sienne.
- *Revient en* : Prêt, ou Lecture seule par P8.
- *Laisse* : le mouvement de l'autre client ; R9.
- *Preuve* : `deg_s46_goto_autre_pendant_seance`, `deg_s46_seance_remplacee_par_un_autre`.

**S47 — La session est perdue pendant la séance.**
- *Source* : D4 ; § 4.7, reprise après une perte de session.
- *Détecte* : comme S02, de la pose de la marque à son effacement.
- *Fait* : perte de session ; à la réouverture, la reprise du § 4.7 : carte redémarrée, séance
  perdue ; séance visible et sienne, interrompue ; séance close sur sa dernière étoile, acceptée ou
  interrompue ; séance d'un autre, laissée.
- *N'émet pas* : aucune trame d'alignement renvoyée ; aucun `:AB#` sur une séance qui n'est pas la
  sienne.
- *Revient en* : Hors session, puis Prêt, ou Lecture seule par P8.
- *Laisse* : R9, sauf une séance close sur sa dernière étoile et acceptée.
- *Preuve* : `deg_s47_perte_de_session_seance_ouverte`, `deg_s47_perte_de_session_apres_la_derniere_etoile`,
  `deg_s47_carte_redemarree_pendant_seance`.

**S48 — Cyclops est coupé ou planté en pleine séance.** La marque de séance est sur le Pi au
démarrage.
- *Source* : contrat §§ 6.6, 6.7 ; § 4.7, reprise après un redémarrage de Cyclops ; R1.
- *Détecte* : la marque, après l'ouverture ; la réponse au `#` de l'ouverture si la coupure a tronqué
  une trame (S10) ; `:GXAS#` et `:GXAn#`.
- *Fait* : une séance par étoiles visible : Lecture seule, motif « séance interrompue », signalée ;
  l'abandon attend la demande suivante de l'utilisateur (§ 4.6, point 1). Aucune séance visible : la
  marque est effacée, rien d'autre.
- *N'émet pas* : aucun `:AB#` sans demande de l'utilisateur ; aucune acceptation, aucun `:AW#` :
  Cyclops ne sait plus quelles étoiles il a envoyées.
- *Revient en* : Hors session, puis Lecture seule « séance interrompue », ou Prêt.
- *Laisse* : la séance ouverte, la monture qui suit avec le modèle de la séance, jusqu'à la demande
  de l'utilisateur ; puis R9. Un modèle clos sans `:AW#` tient en RAM jusqu'au prochain démarrage de
  la carte (R9).
- *Preuve* : `deg_s48_marque_seance_visible`, `deg_s48_marque_seance_finie`,
  `deg_s48_marque_puis_lancer_opm_abandonne` ; [essai D10].

### 5.8 OPM : la première mise en service

**S49 — Les gestes de l'utilisateur à la raquette.** Il centre l'étoile à l'oculaire ; la séance
provisoire est ouverte, une étoile entrée (contrat § 6.7).
- *Source* : contrat § 6.7, étape 3 ; `Command_M.cpp:160-173`.
- *Détecte* : l'octet 3 bits 5-7 = 3, le guidage « boutons », tant que l'utilisateur bouge la
  monture. Un autre état de guidage, ou un goto, n'est pas son geste : S46.
- *Fait* : Cyclops se tait : aucune commande d'alignement, des lectures seulement. À la validation de
  l'utilisateur, il attend que le guidage soit retombé à 0 et la position stable (P10, en AD/Dec :
  le suivi tourne), puis prend la résolution qui donne le décalage œil–tube. Sans validation dans
  `‹attente utilisateur›` : l'interruption (§ 4.7).
- *N'émet pas* : aucune commande d'alignement pendant un guidage ; aucune résolution prise en
  mouvement.
- *Revient en* : la suite de la séance (`:AB#`, puis la construction).
- *Laisse* : la monture que l'utilisateur a bougée.
- *Preuve* : `deg_s49_gestes_boutons_cyclops_muet`, `deg_s49_validation_pendant_le_geste`,
  `deg_s49_attente_utilisateur_depassee`.

**S50 — Cyclops est coupé pendant la séance provisoire.**
- *Source* : contrat § 6.7 (« Une coupure de Cyclops pendant la séance provisoire se reconnaît à sa
  marque au redémarrage ») ; S48.
- C'est S48. La séance provisoire n'a qu'une étoile, et ne peut pas se clore (contrat § 6.7) : au
  redémarrage, elle est visible, sauf si la carte a redémarré aussi. Le suivi continue, et la
  monture tient l'étoile ; Cyclops ne connaît plus le décalage œil–tube que l'utilisateur était en
  train de donner.
- *Preuve* : `deg_s50_coupure_pendant_seance_provisoire`.

**S51 — L'utilisateur abandonne.** Pendant la séance provisoire, ou pendant une construction.
- *Source* : contrat §§ 6.6, 6.7 (« Ce qui l'interrompt proprement »).
- *Détecte* : sa demande.
- *Fait* : l'interruption (§ 4.7).
- *N'émet pas* : aucune commande d'alignement après l'abandon.
- *Revient en* : Prêt.
- *Laisse* : la monture sans modèle (R9), suivi actif : l'ouverture l'a démarré, l'abandon ne
  l'arrête pas (contrat § 4.15). La première mise en service a effacé le modèle enregistré à
  l'ouverture : c'est son prix (contrat § 6.7).
- *Preuve* : `deg_s51_abandon_utilisateur_mise_en_service`, `deg_s51_abandon_utilisateur_construction`.

### 5.9 OPM : le recalage

Le recalage passe par la séquence du § 4.3 : S01 à S37 s'y appliquent. Ce qui suit s'y ajoute.

**S52 — La séquence initiale trouve le suivi arrêté.** C'est le cas au démarrage.
- *Source* : contrat §§ 4.7, 6.2 étape 1, 6.8 ; F7, F8.
- *Détecte* : l'octet 0 bit 0 = 0 aux lectures d'encadrement et aux étapes 1 et 3.
- *Fait* : P10 compare la hauteur-azimut ; le sync démarre le suivi et ouvre la grâce (étape 5 : le
  suivi tourne) ; l'étape 9 se joue au bout de `‹surveillance›`. Un suivi démarré par un autre client
  entre deux lectures comparées rompt P10 : chemin d'abandon.
- *N'émet pas* : rien qui arrête le suivi ensuite.
- *Revient en* : Prêt.
- *Laisse* : le suivi démarré, la maison quittée, la lecture du GNSS finie : ce que l'utilisateur a
  demandé (G4), pas un résidu.
- *Preuve* : `deg_s52_recalage_suivi_arrete`, `deg_s52_suivi_demarre_par_un_autre_entre_deux_lectures` ;
  [test `cm_on_a_stopped_mount_starts_tracking_and_leaves_home`].

**S53 — Le modèle ou les références changent à la relecture.**
- *Source* : contrat §§ 6.2 étape 5, 6.8 étape 3 ; § 4.8.
- *Détecte* :
  - à l'étape 1 ou 3, l'octet 1 bit 3 = 0 : le modèle a été effacé depuis le tronc (S26, S18, S15) ;
  - à l'étape 5, l'octet 99 passé de 0 à 1 : le sync a été absorbé par une séance `:AA#` (5a) ;
  - à l'étape 5, l'octet 1 bit 3 passé à 0, ou l'octet 100 bits 0-4 ≠ 0 : le modèle a été effacé, ou
    une séance ouverte, autour de `:CM#`.
- *Fait* : modèle effacé avant `:CM#` : le chemin d'abandon, signalé ; OPM refait prendra le chemin de
  la construction. 5a : comme au § 4.3. Modèle effacé ou séance ouverte autour de `:CM#` : le
  verdict est celui du tableau de l'étape 5 (la remise à la maison d'une ouverture de séance donne
  5c ou 5e, un modèle changé seul 5g), mais aucun sync correctif ne suit sur une monture sans
  modèle, que le correctif ne recalerait pas : Cyclops signale « monture sans modèle ».
- *N'émet pas* : aucune commande d'alignement ; aucun `:AW#`.
- *Revient en* : Prêt, ou Lecture seule « séance d'alignement » (5a, P8).
- *Laisse* : la monture telle que l'autre client l'a mise ; R4 pour 5a.
- *Preuve* : `deg_s53_modele_efface_avant_recalage`, `deg_s53_recalage_absorbe_par_aa`,
  `deg_s53_modele_efface_apres_cm`.

**S54 — Un sync correctif refusé par P11.**
- *Source* : § 4.5 ; P11.
- *Détecte* : un déclencheur du § 4.5, et l'octet 0 bit 0 = 0 à sa lecture.
- *Fait* : aucune correction ; « recalage à refaire », signalé ; attente d'une nouvelle demande de
  l'utilisateur.
- *N'émet pas* : aucune écriture.
- *Revient en* : Prêt, avec « recalage à refaire ».
- *Laisse* : le sync qui a mal tourné, tel quel, avec le résidu qui l'a fait naître (R1, R6, R7), et le
  suivi arrêté par celui qui l'a arrêté.
- *Preuve* : `deg_s54_correctif_refuse_par_p11` (le refus `tracking_stopped` de la liaison, rien
  d'écrit) ; la demande de l'utilisateur qui suit, au pointage : `tenue_s54_demande_utilisateur_apres_refus`.

### 5.10 La liaison : la monture, la raquette, la voie, le démon, le GNSS

Ces situations disent ce que la liaison du démon voit et fait sur le fil, avec ses trois sources
(contrat § 0). Chacune donne, en plus des rubriques du § 5 :
- **Cible** : ce que devient la cible que tient le démon (contrat § 13.2) ; quand elle est gardée,
  la tenue qui la centre est au § 5.11 ;
- **Relu** : ce que la liaison relit, et quand.

Une séquence ou une séance abandonnée l'est selon les situations des §§ 5.1 à 5.9, que chacune cite.

**S55 — La monture éteinte ou muette au démarrage du démon.**
- *Source* : contrat §§ 2.3, 2.5 (D5), H7 ; F4 ; S01.
- *Détecte* : l'ouverture échoue, `‹N échecs›` fois de suite (S01). Derrière le relais, la raquette
  n'a pas de réponse à ses lectures d'identification (S58).
- *Fait* : le pointage reste Hors session et rouvre toutes les `‹période de reprise›` (S01). Le relais
  passe les trames de la raquette, sans réponse. La voie refuse ses actions (`mount_searching`).
  Aucune heure de la carte n'est lue ni publiée ; l'heure n'est pas établie (contrat H7). L'horloge
  du Pi est celle que chrony tient : la liaison ne la règle jamais.
- *N'émet pas* : rien d'autre que `#`, `:GVP#`, `:GVN#` ; aucune trame de la voie.
- *Revient en* : Hors session, puis Prêt ou Lecture seule à la première ouverture réussie.
- *Cible* : aucune ; un goto d'une app est refusé (`2`, étude E8 § 4.2), puisque rien ne peut le
  faire.
- *Relu* : tout, à la première ouverture réussie (D5), l'heure et le lieu compris (contrat H7).
- *Laisse* : rien de posé.
- *Preuve* : `deg_s55_monture_muette_au_demarrage_du_demon`, `deg_s55_raquette_derriere_une_monture_muette` ;
  [carte 6].

**S56 — La monture muette en cours de séance.** Câble débranché, carte éteinte, boucle bloquée
durablement.
- *Source* : D3, D4 ; contrat § 0 (garde « réponse perdue »), § 13.1 ; S02, S03, S42, S47.
- *Détecte* : `‹N échecs›` échanges ratés de suite, ceux du pointage comme ceux du relais et de la
  voie.
- *Fait* : perte de session (S02). Une séquence en cours suit S03, une montée S42, une séance S47. Le
  relais passe toujours les trames de la raquette, sans réponse : elle compte ses échecs, et
  redémarre au-delà de quatre (S59), comme sur sa carte d'origine. La voie refuse ses actions
  (`mount_mute`). Un déplacement en cours ne peut plus être arrêté : la ligne ne porte rien. À la
  réouverture, un `:Q<d>#` de la voie repart tant que le guidage relu n'est pas revenu à 0 (contrat
  § 13.1) ; un déplacement de la raquette resté sans arrêt l'est par la [proposition 11].
- *N'émet pas* : aucune écriture du pointage renvoyée avant qu'un `:GXAS#` valide ait montré son
  effet (D4).
- *Revient en* : Hors session, puis Prêt.
- *Cible* : **gardée** pendant la perte, sans rien émettre ; la tenue reprend à la réouverture si la
  relecture le permet (étude E9, § 2.5) ; le décalage de vitesse marqué est annulé à la
  réouverture (S88). Si la réouverture montre une carte redémarrée, c'est
  S57.
- *Relu* : tout, à la réouverture (D5) : versions, hypothèses, heure et lieu, état.
- *Laisse* : comme S03 pour une séquence interrompue ; un axe qui a avancé pendant la perte, s'il
  bougeait.
- *Preuve* : `tenue_s56_monture_muette_cible_gardee` (la cible du pointage, point 3), `deg_s56_deplacement_voie_arrete_a_la_reouverture`
  (1d : un `move` de la voie), `deg_s56_raquette_sans_reponse` (1c) ; la réouverture qui relit tout :
  `deg_s56_reouverture_relit_tout` ; le déplacement de la raquette resté sans arrêt, la
  [proposition 11] : `deg_s62_deplacement_orphelin_a_l_ouverture`.

**S57 — La carte redémarre.** Par un réglage relayé (`:SXME,…#`, `:SXEE,…#`, `:SXOI,…#`, `:S!n#`,
`:$!#`, `:$$#`), par son alimentation, ou par un client sur l'USB (S31).
- *Source* : contrat § 0 (garde « redémarrage de la carte »), § 7 ; F2, F4 ; S11, S31.
- *Détecte* : relayé, la trame elle-même, puis la vérification par `:GVP#` qui n'a pas de réponse ;
  la ligne se tait 4,46 s au moins (F4). Par l'alimentation, la ligne muette 3,46 s au moins, d'où une
  perte de session (S11), ou, si personne ne parlait, l'état de redémarrage à la relecture suivante.
- *Fait* : S11 : la session perdue, puis l'ouverture complète, qui relit H3, H4 et les codeurs, que
  la trame a pu changer (F2), et l'heure et le lieu, dont l'origine établie est oubliée (contrat H7).
  Une séquence ou une séance en cours est perdue (S11, S47). Le relais passe les trames de la
  raquette, sans réponse pendant le silence (S56).
- *N'émet pas* : aucune restauration de T0 ; aucun sync correctif (P11) ; rien qui relance le suivi.
- *Revient en* : Hors session, puis Prêt ou Lecture seule selon les hypothèses relues.
- *Cible* : **lâchée**, et dite (« monture redémarrée ») [proposition 12] ; pendant une tenue,
  S87 : la carte n'a plus de décalage de vitesse, la marque est effacée.
- *Relu* : tout (D5) ; le modèle rechargé ou non de l'EEPROM (F4).
- *Laisse* : l'état de redémarrage (F4), le même que sans Cyclops.
- *Preuve* : `deg_s57_reglage_relaye_redemarre_la_carte`, `deg_s57_alimentation_coupee_en_tenue` ;
  le redémarrage vu et l'origine de l'heure oubliée : `deg_s57_alimentation_coupee_carte_redemarree` ;
  [carte 5], [carte 6] ; [test `point_05_a_restart_silences_the_line_then_returns_the_reboot_state`].

**S58 — La raquette n'est pas identifiée.**
- *Source* : `TeenAstroSHC/SmartController.cpp:101-113` ;
  `libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:197-210` ;
  `4_Firmware/shc_cyclops_teenastro/src/main.cpp:251-258`.
- *Détecte* : le relais voit ses lectures d'identification, `:GVP#`, `:GVN#`, `:GVD#`, `:GVB#`, `:GVb#`.
  Elle n'est identifiée que si toutes répondent, `TeenAstro#` en tête. Sinon, après dix essais, la
  raquette portée se relance : sa connexion au relais se ferme et se rouvre, et elle recommence ;
  avec ses délais de 4 000 ms, environ 45 s par tour [I : monture muette, chaque essai est un
  `:GVP#` sans réponse, qui attend son délai de 4 000 ms (`4_Firmware/shc_cyclops_teenastro/Makefile`,
  `SHC_TIMEOUT_MS`), le `&&` de `updateV` arrêtant l'essai à ce premier échec
  (`libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:197-209`), puis 500 ms d'attente
  (`TeenAstroSHC/SmartController.cpp:102-108`) : 10 × 4,5 s = 45 s ; s'y ajoutent le message de
  version, 1,5 s (`SmartController.cpp:109`), et les 2 s avant la relance par `shc-run`
  (`4_Firmware/image/br2-external/board/zero2w-shc/overlay/usr/lib/cyclops-shc/shc-run:62-68`). Rien
  ne l'a mesuré].
- *Fait* : rien sur le fil : le relais passe ses trames. Le démon publie la raquette non identifiée,
  et la bascule montre « Raquette / connexion… » (étude E9, § 2.1).
- *N'émet pas* : rien à sa place : la liaison ne répond jamais à la raquette au nom de la carte, sauf
  la [proposition 3].
- *Revient en* : l'état du pointage, inchangé.
- *Cible* : sans effet.
- *Relu* : rien de plus.
- *Laisse* : rien.
- *Preuve* : `deg_s58_raquette_non_identifiee_monture_muette`, `deg_s58_raquette_identifiee_apres_la_monture`.

**S59 — La raquette redémarre en session.** Après plus de quatre échecs de suite
(`libraries/TeenAstroMountStatus/TeenAstroMountStatus.cpp:755` ; `TeenAstroSHC/SmartController.cpp:384-397`),
après un réglage qui le demande (`TeenAstroSHC/Settings_Mount.cpp:98, 140`, et les autres
`powerCycleRequired`), ou sur un plantage.
- *Source* : F10 ; contrat § 0 (garde « sérialisation », « séance `:AA#` ») ; contrat § 8 (un
  déplacement sans fin).
- *Détecte* : sa connexion au relais se ferme, puis se rouvre ; ses lectures d'identification passent
  de nouveau.
- *Fait* : une trame à moitié reçue meurt avec la connexion : rien n'en atteint la carte (F10). Un
  déplacement relayé sans son arrêt est arrêté par la liaison [proposition 10]. Une séance `:AA#`
  relayée reste ouverte sur la carte : la suspension des syncs du pointage dure jusqu'à sa fin
  (contrat § 0), et le démon le dit ; la raquette relancée peut l'abandonner par son menu.
- *N'émet pas* : rien d'autre que le `:Q<d>#` de la [proposition 10].
- *Revient en* : l'état du pointage, inchangé.
- *Cible* : sans effet : un redémarrage de la raquette ne bouge pas le tube.
- *Relu* : rien de plus que la lecture ordinaire.
- *Laisse* : la carte telle que les dernières trames entières l'ont laissée.
- *Preuve* : `deg_s59_raquette_redemarre_trame_coupee`, `deg_s59_raquette_coupee_en_deplacement`,
  `deg_s59_raquette_redemarre_seance_aa_ouverte`.

**S60 — Une trame de la raquette ou de la voie arrive pendant une séquence du pointage.**
- *Source* : F1, F10 ; contrat § 0 (garde « sérialisation »).
- *Détecte* : rien pendant la séquence : la trame attend sa fin. La séquence suivante voit, à sa
  relecture, ce que la trame a changé.
- *Fait* : la séquence en cours va à son terme sans elle, puis la trame passe. La suite se juge sur la
  relecture : un déplacement rompt P3 et P10 (S25) ; un sync rompt P10 (S21) ; une cible n'est que la
  T0 de la séquence suivante (S20) ; un réglage se voit à l'étape 0 ou 8 (S15, S16, S18). Entre deux
  séquences d'une séance d'OPM, une trame qui bouge le tube ou touche à l'alignement interrompt la
  séance (S46) ; une lecture n'y change rien.
- *N'émet pas* : aucune trame du relais ni de la voie au milieu d'une séquence.
- *Revient en* : selon la situation qui juge l'effet.
- *Cible* : selon le geste (contrat § 13.2).
- *Relu* : par la séquence suivante, comme toujours.
- *Laisse* : comme la situation qui juge l'effet.
- *Preuve* : `deg_s60_trame_raquette_attend_la_fin_de_la_sequence` (1c : derrière une opération de
  la liaison, la séquence d'aujourd'hui), `deg_s60_deplacement_voie_entre_deux_etoiles` (point 5) ;
  l'attente mesurée derrière le trafic de 1c :
  `the_wait_of_the_handsets_frames_behind_the_liaison_is_measured` ; [carte 17].

**S61 — La raquette lance un goto, un parc, un retour maison ou un sync pendant une séquence de
Cyclops.**
- *Source* : contrat §§ 4.7, 4.8, 13.2 ; F10, F12 ; S21, S22, S26, S41, S46 ; R11.
- *Détecte* : la trame relayée et sa réponse ; puis la relecture.
- *Fait*, selon le moment :
  - **pendant une séquence de sync** (étapes 0 à 8) : la trame attend la fin (F10), et la séquence se
    juge sans elle ; la suivante voit le goto (P2) ou le sync (P10) : S22 ou S21 ;
  - **pendant une montée d'OPM, ou le goto vers une étoile d'une séance** : un goto de la raquette
    (`:MS#`, `:MA#`, `:MU#`) est répondu `5` par le relais, sans être envoyé [proposition 3]. Sans
    elle, la carte le refuserait de même, mais en laissant la montée sans pilote et un arrêt en
    attente (contrat § 4.8 ; R11). Un parc ou un retour maison est refusé par la carte (`0`) tant que
    la monture bouge (`MountParkHomeController.cpp:139, 256`) ; un sync est refusé sans réponse
    (contrat § 4.7). Un `:Q#` de la raquette arrête la montée (S41) ; tombé pendant l'attente
    d'arrivée, il laisse un arrêt qui stoppe la montée suivante dès son départ (F12), que S40 refait
    au plus `‹N montées›` fois ;
  - **entre deux étoiles d'une séance** : S46 ;
  - **pendant le goto de centrage d'une tenue** : S68 (la [proposition 3], pour le goto) et S69
    (la [proposition 7], pour un `:Q#`).
- *N'émet pas* : jamais `:Q#` (contrat § 13.1) ; jamais un goto du pointage sur un goto relu (contrat
  § 8).
- *Revient en* : Prêt, ou la suite de la séquence.
- *Cible* : selon le geste (contrat § 13.2) : un goto en AD/Dec accepté devient la cible ; un parc ou
  un retour maison accepté la fait lâcher ; un sync la garde ; un geste refusé ne la change pas.
- *Relu* : la réponse de la trame relayée, puis l'octet 0 bit 1, l'octet 100 bits 5-7, la cible
  (octets 52 à 67) et la position.
- *Laisse* : le geste de la raquette, accepté ou refusé ; R11 sans la [proposition 3].
- *Preuve* : `deg_s61_goto_raquette_pendant_la_montee`, `deg_s61_parc_raquette_pendant_un_sync`,
  `deg_s61_sync_raquette_entre_deux_etoiles`, `deg_s61_arret_raquette_pendant_l_attente_d_arrivee`
  (points 3 et 5) ; la [proposition 3] tenue par le relais, sur un goto lancé par un client sur
  l'USB, sans séquence du pointage (1c) : `deg_s61_goto_raquette_pendant_un_goto_repond_5` ; un
  `:Q#` de la raquette sur un goto, la [proposition 7] publiée : `proposition_07_a_q_during_a_goto_lets_go`.

**S62 — Le démon redémarre au milieu d'une séquence de sync ou d'OPM.** Plantage, chien de garde,
coupure du Pi.
- *Source* : S33, S42, S48, S50 ; contrat § 2.6, H7 ; F10, F11.
- *Détecte* : ce que S33 et S48 détectent ; à l'ouverture, un guidage relu qu'aucune source ne tient.
- *Fait* : pour le pointage, S33 (une séquence de sync), S42 (une montée), S48 et S50 (une séance,
  avec sa marque). Le relais meurt avec le démon : la raquette perd sa connexion, compte ses échecs
  et redémarre (S59). Un déplacement relayé sans son arrêt laisse l'axe avancer (F11) : à
  l'ouverture, la [proposition 11] l'arrête. L'heure : [proposition 2].
- *N'émet pas* : aucune restauration (S33) ; aucun `:AB#` sans demande de l'utilisateur (S48).
- *Revient en* : Hors session, puis Prêt, ou Lecture seule « séance interrompue » (S48).
- *Cible* : **perdue** avec le démon : rien ne la garde entre deux démarrages (spec de l'atelier,
  § Système : seuls le décalage œil–tube et la marque de séance survivent). La tenue ne reprend pas
  d'elle-même ; l'utilisateur redonne une cible.
- *Relu* : tout, à l'ouverture (D5), puis `:GXAn#` si la marque est là (§ 4.7).
- *Laisse* : R1 et R3 ; la séance ouverte de S48.
- *Preuve* : `deg_s62_demon_redemarre_en_sync`, `deg_s62_demon_redemarre_en_seance` (points 3 et 5),
  `deg_s62_deplacement_orphelin_a_l_ouverture` (1c) ; [essai D8], [essai D10].

**S63 — Le GNSS sans fix, pas de GNSS, ou l'heure non établie.**
- *Source* : contrat H7, [propositions 1 et 2] ; spec de l'atelier, H4 ; F5, F7 ; [carte 15],
  [carte 16].
- *Détecte* : à l'ouverture, et à chaque `:GXAS#` tant que la carte est à la maison ou parquée,
  l'octet 3 bits 0 à 2 ; les mises à l'heure relayées (contrat H7). Hors de la maison et du parc, les
  drapeaux ne disent rien : les bits 1 à 4 tombent, le bit 0 reste, il dit seulement qu'un GNSS a été
  trouvé au démarrage de la carte (contrat H7) [test
  `point_12_a_gnss_fix_sets_the_clock_once_at_home_and_its_flags_fall_away_from_home`].
- *Fait* : l'heure de la carte est publiée, marquée non établie, avec l'écart de l'horloge du Pi à
  elle ; elle n'est pas propagée au Pi [décision de l'architecte, 2026-10-19, #310] ; « heure non
  établie » est signalé ; OPM, le sync, le goto de centrage et la sync du décalage œil–tube sont
  refusés (`no_time_site`). Quand la carte se met à l'heure du GNSS (le bit 2 monte), ou qu'une mise
  à l'heure à la main passe par le relais, l'heure est publiée de nouveau, établie, et le signal
  tombe.
  Une carte qui quitte la maison sans fix ne se mettra plus à l'heure du GNSS avant d'y revenir
  (contrat H7 ; F7) [test `point_12_a_board_that_left_home_without_a_fix_sets_its_clock_once_back_home`].
- *N'émet pas* : jamais l'heure ni le lieu (contrat H7, § 8), ni `:gs#`, ni `:gt#`.
- *Revient en* : Prêt : les lectures, le relais et la voie continuent.
- *Cible* : une cible tenue est gardée. Un goto d'une app est refusé (`2`, étude E8 § 4.2). Un goto en
  AD/Dec de la raquette passe : il devient la cible (contrat § 13.2), mais son centrage attend
  l'heure établie.
- *Relu* : l'octet 3 et les octets 6 à 11 à chaque `:GXAS#` ; le lieu à chaque ouverture et après une
  trame de site relayée.
- *Laisse* : rien de posé.
- *Preuve* : `deg_s63_sans_fix_opm_refuse` (point 5) ; le sync et le goto de centrage refusés par le
  pointage : `tenue_s63_sans_heure_sync_et_centrage_refuses` ; `deg_s63_fix_a_la_maison_heure_etablie`,
  `deg_s63_reglage_a_la_main_relaye`, `deg_s63_sortie_de_la_maison_sans_fix`,
  `deg_s63_demon_redemarre_hors_de_la_maison` (l'horloge du Pi d'accord avec la carte dès le départ,
  comme chrony la tient) ; l'heure non établie, publiée marquée, l'écart publié et l'horloge du Pi
  laissée telle quelle : `deg_s63_sans_fix_heure_non_etablie` ; le point d'entrée du réglage à la main, pour 1c :
  `entree_du_reglage_a_la_main_pour_1c` ; [carte 15], [carte 16]. La fausse monture a le GNSS et
  l'horloge que ces tests demandent (§ 7, points 12 et 13) [test
  `point_13_the_clock_after_a_power_cut_is_kept_or_lost_as_the_test_sets_it`].

**S64 — Une trame de la voie refusée par la carte.**
- *Source* : contrat § 13.1 ; F11, F12.
- *Détecte* : rien à la réponse : il n'y en a pas. La relecture : le guidage relu à 0 après
  `:M<d>#` ; l'octet 1 bits 0-2 qui ne vaut pas v après `:R<v>#` ; le guidage encore à 3 après
  `‹délai freinage›` derrière un `:Q<d>#`.
- *Fait* : `move` ou `rate.set` refusé, avec le motif que la relecture donne : `mount_busy` (un goto,
  un parc, un autre guidage), `hypothesis_broken` (moteurs coupés), `push_to`. Un arrêt non relu :
  `:Q<d>#` de nouveau, au plus `‹N arrêts›` fois, puis `:Q#` si aucun goto n'est relu (contrat
  § 13.1). Au-delà, le démon signale « déplacement non arrêté », et ne fait rien d'autre.
- *N'émet pas* : aucune trame de la voie renvoyée avant sa relecture, sauf l'arrêt ; jamais `:Q#` sur
  un goto relu (F12).
- *Revient en* : l'état d'avant.
- *Cible* : un déplacement refusé ne recadre rien.
- *Relu* : l'octet 3 bits 5-7 et l'octet 1 bits 0-2, au `:GXAS#` qui suit la trame.
- *Laisse* : la monture telle qu'elle était, ou l'axe qui avance encore, signalé.
- *Preuve* : `deg_s64_deplacement_refuse_parque`, `deg_s64_vitesse_ignoree_pendant_un_deplacement`,
  `deg_s64_arret_non_relu`.

### 5.11 L'étape du guidage : la tenue continue par décalage de vitesse

Ces situations disent ce que fait Cyclops quand la tenue continue de la cible tourne mal [décision
de l'humain, 2026-10-17 : la tenue est continue, par décalage de vitesse]. Elles reportent
l'inventaire SG01 à SG37 de l'étude E11 (§ 5), **renumérotées S65 à S101 dans le même ordre** (SGnn
devient S(nn + 64)), sous les arbitrages de l'architecte (E11 § 11, K1, 2026-10-17) : ce qu'ils ne
retiennent pas n'y est pas, ce qu'ils modifient y est sous sa forme modifiée. **Elles précèdent le
code** de la tenue : leurs preuves `tenue_s…` sont les noms que porteront les tests de la tenue, sur
le banc hôte (ticket K7). **La part de la liaison est tenue** (ticket K4, #163) : l'opération du
décalage de vitesse, ses tests `deg_s…` nommés ici et au § 12 (§ 0, « Preuves »). Qui tient chacune
est au § 12.

Chacune donne les rubriques du § 5, et :
- **Revient en** : la phase de la tenue (§ 3.1), avec son motif ;
- **Cible** : ce que devient la cible tenue (contrat § 13.2).

**La tenue, en bref** (étude E11 §§ 2 et 3 ; sa loi n'est pas une dégradation, § 0). À chaque
résolution valide, environ une par `‹période tenue›`, la boucle calcule l'écart de la visée à la
cible, la référence que le pointage lui donne, le prédit sur la latence d'après les commandes
qu'elle a posées, et pose par la liaison un décalage de vitesse (ρ, δ) qui annule la dérive propre
de la carte et ramène l'écart à zéro, sous `‹borne›` et `‹Δu max›` (contrat § 6.4). La carte traduit
ce décalage en vitesses d'axe par son propre modèle, que la tenue ne suppose pas juste : elle mesure
la réponse de la visée à la commande, et estime la dérive. La carte n'a ni rampe ni drapeau
d'écrêtage : le « sans à-coup » et la prévision de l'écrêtage sont à la charge de la tenue (contrat
§§ 4.9, 10, points 18 à 20).
*Remplace « le pointage calcule l'écart […] d'après les commandes qu'il a posées, et pose » : le
décalage de vitesse appartient à la boucle, à qui le pointage donne la référence [décision 1, #341 ;
`plans/architecture-fonctionnelle.md` §§ 3.7, 3.8 ; contrat de la conduite § 12, E7].*

**La règle** [A 2026-10-24, sur la décision de l'humain du même jour ; `plans/survie.md` § 5.4] :
**aucun grand mouvement automatique ne répond à un écart que rien n'explique.** Le petit et le lent
se corrigent seuls ; le grand et le soudain se relocalisent sans bouger, puis attendent qu'un humain
dise « reviens ». L'instant où une force a bougé le tube est celui où quelqu'un est contre lui, et
Cyclops ne distingue pas un choc de l'utilisateur qui pousse son Dobson à la main : ramener le tube
de force, ce serait aller contre lui (la règle d'usage, [H, 2026-10-18]).

**Le grand écart** (étude E11 § 3). L'acquisition d'une cible nouvelle passe toujours par un goto.
Le grand écart est la séquence qui recale la carte et centre la cible de la tenue ; jamais sur une
seule résolution (S90). **Ce qui la déclenche, et rien d'autre** :
- **l'acquisition** : après un goto que l'utilisateur a demandé (d'une app, de la raquette, de
  l'écran ; S95), les étapes 4 et 5 à l'arrivée, et, si l'écart reste au-delà de `‹écart reprise›`,
  un nouveau tour, jusqu'à `‹N centrages›` (S67). **Il reste automatique** : le mouvement continue
  ce que l'utilisateur a demandé ;
- **un écart que les commandes de Cyclops expliquent** : au-delà de `‹écart goto›` sur `‹N écart›`
  résolutions valides de suite, la dérive de son propre décalage de vitesse pendant une perte de
  session ou un gel (S88, R13), ou une procédure que l'utilisateur a demandée (S98) ; et, une fois,
  sa propre commande qui diverge (S100). Aucune force n'a bougé le tube : le mouvement défait ce que
  Cyclops a fait [I : la règle ne vise que l'écart que rien n'explique ; ce déclencheur est celui
  d'avant, borné à ces cas] ;
- **la demande de reprise de l'utilisateur**, après un écart que rien n'explique (« L'écart
  inexpliqué », ci-dessous) : la séquence entière, de l'étape 1.

**Ce qui ne la déclenche plus** : un écart que rien n'explique, au-delà de `‹écart goto›` (S90 :
relocalisé sans mouvement, la tenue suspendue) ; un temps de rattrapage au-delà de `‹rattrapage
max›` (« Le rattrapage trop long », ci-dessous). Un écart sous `‹écart goto›` se corrige en continu,
comme avant.
*Remplace « En tenue, le pointage bascule au grand écart quand l'écart prédit dépasse `‹écart goto›`
sur `‹N écart›` résolutions valides de suite, ou quand le temps de le rattraper à la borne dépasse
`‹rattrapage max›` » : un choc faisait pivoter le tube de lui-même, trois résolutions après, vers la
cible, sans geste de personne [H et A 2026-10-24 ; `plans/survie.md` § 5.4].*

La séquence (contrat § 6.3) :
1. **la boucle suspendue, annuler son décalage de vitesse et relire l'annulation** (contrat § 6.4) ;
   sans elle, le sync n'a pas lieu : une vitesse autre que sidérale fait tomber P10 (S24)
   [arbitrage de l'architecte, 2026-10-17, E11-7] ;
   *Remplace « annuler le décalage de vitesse et relire l'annulation » : le pointage suspend la
   boucle, qui annule son décalage (§ 3.1).*
2. attendre la stabilité de P10, puis le sync qui préserve la cible (§ 4.3), sur une résolution
   valide d'au plus `‹âge max›` (G3) ;
3. le goto de centrage **vers la cible de la tenue** (contrat § 6.3) : un `:MS#` si c'est la cible
   de la carte, « poser C, `:MS#`, restaurer T0 » après un recadrage ; son arrivée, que la liaison
   suit et publie, bornée par `‹durée max d'un goto›` ;
4. attendre une résolution **dont la pose commence après** l'arrivée relue, plus `‹stabilisation›` ;
5. revenir au continu si l'écart est sous `‹écart reprise›` : l'estimation de la dérive repart de sa
   valeur d'avant si le pointage n'a presque pas bougé, de zéro sinon, et celle de la réponse
   repart de la réponse nominale, sa confiance rouverte (le sync a changé le modèle de la carte).
   Sinon un nouveau tour, jusqu'à `‹N centrages›`, puis le continu quand même (S67).

**Où va le goto de centrage : la cible de la tenue** [H, 2026-10-18 ; arbitrage de l'architecte,
E12-13 ; étude E12 § 11.1]. Cyclops tient le tube sur la dernière position voulue par
l'utilisateur, et ne va jamais contre elle. La cible de la tenue est cette intention : la cible de
son dernier goto, ou la position où il a mis le tube s'il l'a déplacé depuis (S93, S94) ; un nouveau
goto ou un nouveau déplacement la remplace. Quand la tenue décroche, Cyclops revient à **cette**
cible, jamais à une plus ancienne.
- Le sync restaure la cible de la carte, celle de la raquette ou d'un autre client (contrat § 6.2) :
  un goto sans sync irait à la cible dans le modèle de la carte, que le grand écart vient de prendre
  en défaut.
- **Sans recadrage depuis le goto**, la cible de la tenue est celle de la carte (S95 : la cible relue
  devient la cible) : le goto de centrage est un `:MS#` vers elle.
- **Après un recadrage**, la carte garde l'ancienne cible : un `:MS#` seul ramènerait le tube vers
  elle, contre ce que l'utilisateur a cadré, et finirait en « centrage impossible » (S67) ; le
  rattrapage par le décalage de vitesse est trop lent pour un grand écart (`‹rattrapage max›`). Le
  goto **pose C, la cible de la tenue, lance `:MS#`, puis restaure T0** (contrat § 6.3) : il va à C,
  et la cible de la raquette reste à la carte, puisque la carte ne lit la cible qu'au lancement du
  goto (contrat § 4.8). Poser C sans restaurer détruirait la cible de la raquette : exclu.

**L'écart inexpliqué : se relocaliser, oui ; repartir seul, non** [H 2026-10-24 : « choc détecté,
système arrêté, confirmer pour reprise » ; A 2026-10-24 ; `plans/survie.md` § 5.4, option C]. Est
**inexpliqué** un écart au-delà de `‹écart goto›`, cohérent sur `‹N écart›` résolutions valides de
suite, que ni une commande sur le fil ni le modèle n'expliquent (S90). Il peut se voir en tenue, ou
au retour du ciel (S89). Quand il se voit :
1. **la tenue suspendue, motif `unexplained_shift`, la cible gardée** ; la boucle annule son
   décalage de vitesse et relit l'annulation (R-suspendre). « Choc détecté, système arrêté,
   confirmer pour reprise » est dit sur la raquette et sur le téléphone : la phrase du motif, qu'il
   porte dans la table unique, où le ticket qui le code l'ajoute (`7_Docs/contrat-socket-liaison.md`
   § 5) ;
2. **la carte recalée sur le ciel, sans aucun mouvement** : la stabilité de P10, puis le sync qui
   préserve la cible (§ 4.3), sur une résolution valide d'au plus `‹âge max›` (G3). Un sync ne bouge
   pas le tube ; il remet la carte d'accord avec le ciel, et son goto suivant, de n'importe qui,
   ira au bon endroit. **Si ses préconditions ne tiennent pas** (le tube oscille encore, l'heure
   n'est pas établie, une Lecture seule, un refus de la liaison), **rien ne s'écrit**, et le motif
   du refus est publié avec la suspension ; le pointage redemande le sync à la résolution valide
   suivante tant que la suspension dure et qu'aucun ne l'a fait, la liaison le bornant par ses
   propres gardes (`‹N séquences›`, `‹pause›`, S05) ;
3. **les termes de la fiche dont la phase dépend du train d'entraînement deviennent douteux** : ceux
   du domaine `motor_angle` (`7_Docs/contrat-fiche.md` §§ 5.1, 6.2, 6.3, la raie et l'erreur au pas
   complet). On ne sait pas si le tube a glissé en aval de l'entraînement, ou si l'entraînement a
   été forcé, des pas perdus [A 2026-10-24]. **Tant qu'un terme est douteux, l'anticipation ne
   s'en sert pas**, ni en tenue ni à l'aveugle (S89). Le ciel tranche : la boucle réestime sa phase
   en ligne, comme celle d'un autre enregistrement (contrat de la fiche §§ 6.2, 9), et ne lui rend
   son poids qu'une fois la phase confirmée — un résidu qui suit l'angle moteur dit qu'elle a
   bougé. Le critère de la confirmation est à la loi de la boucle (K7), pas une dégradation ;
4. **la reprise attendue d'un humain.** Rien ne bouge le tube vers la cible sans **la demande de
   reprise** de l'utilisateur, ci-dessous. La suspension n'est pas une attente au sens de G2 :
   aucune séquence ne tient le fil, aucun décalage n'est posé ; c'est un état nommé, comme la
   suspension `tracking_rate_changed` qui attend déjà une action de l'utilisateur (S75, S76).

**Ce qui finit la suspension** : la demande de reprise ; un geste de l'utilisateur qui donne une
cible nouvelle, un goto (S95) ou un recadrage (S93, S94), comme en tenue ; un geste qui fait lâcher
(S96, S99), ou l'abandon de Service (contrat de la conduite, ligne 6). Jamais le temps qui passe,
jamais le ciel seul.

**La demande de reprise** (`pointing.resume`, le nom proposé ici). C'est un message de
l'utilisateur au pointage, de l'interface (la raquette sur le HAT, le téléphone) : **son message
s'écrit dans le contrat du pointage**, à écrire avec sa brique (P3h, K7) ; ce document n'en dit que
le sens et les préconditions. Elle n'est acceptée que si, à son arrivée :
- la tenue est `suspended`, motif `unexplained_shift`, la cible gardée ;
- la conduite est en Service et le pointage y détient `mount` (`7_Docs/contrat-conduite.md` § 1 ;
  sinon `no_command_right`) ;
- la session est Prêt (sinon le motif de la Lecture seule, § 3.1) ;
- une résolution valide est là (G3 ; sinon `no_solve`, ou `camera_absent`) ;
- l'heure est établie (sinon `no_time_site`, S63).

Les préconditions du sync (§ 4.2) et du goto de centrage (contrat § 6.3, étape 1) restent celles de
leurs opérations, que la liaison juge et refuse avec leurs motifs (`not_still`, `mount_busy`,
`mount_error`, …). **Une demande refusée, ou un sync que la liaison refuse ensuite, ne bouge
rien** : la tenue reste, ou revient, `suspended` (`unexplained_shift`), et le motif du refus est
dit ; un goto de centrage refusé ou arrêté suit S65 à S69. **Acceptée**, la tenue passe `recentering` et joue le grand écart de son étape 1 : le sync se refait
sur une résolution fraîche, même si l'étape 2 ci-dessus l'avait fait, puisque le tube a pu bouger
encore pendant l'attente ; puis le goto de centrage vers la cible de la tenue, et le retour au
continu (étape 5). Les termes douteux le restent jusqu'à ce que le ciel confirme leur phase.

**Le rattrapage trop long.** Quand le temps de rattraper l'écart à la borne dépasse
`‹rattrapage max›` — une rampe qui ne se rattrape pas, ou un petit saut accepté (S90) que la borne
rattrape lentement —, la tenue ne bascule plus : c'est l'alarme **« le modèle n'explique plus »**
(la veille, architecture fonctionnelle de l'atelier § 3.9 ; `7_Docs/contrat-conduite.md`, ligne 14),
publiée sans changer de phase. La tenue continue sous `‹borne›` et `‹Δu max›` ; si l'écart dépasse
ensuite `‹écart goto›` sans explication, c'est S90. Un rattrapage qui avance n'est pas une
divergence (S100).

**Les règles de toutes ces situations** [arbitrage de l'architecte, 2026-10-17, E11-5 et E11-7] :
- **R-lâcher** : quand le pointage lâche sa cible (`released`), la boucle annule son décalage de
  vitesse, et relit l'annulation (contrat § 6.4). Sans Cyclops, il n'y aurait pas de décalage de
  vitesse (G4).
- **R-suspendre** : quand le pointage suspend la tenue (`suspended`), la boucle annule son décalage
  de vitesse. Le ciel perdu ne suspend pas tant qu'une fiche valide s'anticipe : c'est la tenue à
  l'aveugle, `blind`, où la boucle pose l'anticipation et renouvelle le bail à chaque pose ; il
  suspend, et la boucle annule, quand plus rien ne s'anticipe (S89).
  *Remplace « **sauf** pour le ciel perdu, où l'anticipation seule continue jusqu'à » un second
  délai de 30 s : aucun délai n'arrête l'anticipation d'une fiche valide [H 2026-10-24 ;
  `plans/survie.md` § 5.1].* Pour la monture muette, l'annulation ne peut pas partir tant que la
  session est perdue : elle part à la réouverture, où la liaison annule le décalage de vitesse
  marqué, que le bail ait expiré ou non ; la boucle, si elle vit, repose ensuite (S88 ; contrat
  § 6.4, « À l'ouverture »). Il n'est pas gardé quand le bail court encore [arbitrage de
  l'architecte, 2026-10-18] (« Ce qui a été arbitré », ci-dessous).
  *Remplace, dans R-lâcher et R-suspendre, « il annule son décalage de vitesse » et « le pointage,
  s'il vit, repose » : le pointage lâche la cible ou suspend la tenue, la boucle annule et repose
  [décision 1, #341 ; contrat de la conduite § 12, E7].*
- **R-relu** : la commande que la tenue intègre est celle que la relecture montre (G1), jamais celle
  qu'elle a demandée.
- **Aucun décalage de vitesse pendant une procédure de Cyclops** (une sync du décalage œil–tube, un
  recalage d'OPM, le sync du grand écart) : annulé et relu avant sa première trame (S98) ; **ni
  pendant un goto relu** : aucune pose tant que l'état relu montre un goto (S66, S95).
- **La liaison n'annule jamais le décalage de vitesse d'un autre client**, hors R12 et R14 (contrat
  § 6.4, « le propriétaire »). Elle ne refuse pas une pose par-dessus : c'est **la boucle** qui n'en
  demande jamais, sauf sur une action de l'utilisateur, qui accepte alors de remplacer le décalage
  de l'autre (S75, S76 ; `7_Docs/contrat-socket-liaison.md` § 4.5).
  *Remplace « c'est le pointage qui n'en demande jamais » : la boucle pose [décision 1, #341].*

#### Le goto de centrage

**S65 — Le goto de centrage est refusé.** `:MS#` répond autre chose que `0`.
- *Source* : contrat § 4.8 (la table des refus) ; contrat § 6.3.
- *Détecte* : la réponse ; puis `:GXAS#`.
- *Fait* : selon le code : `1` (sous la hauteur minimale) → `suspended`, motif `below_horizon` ; `8`
  (au-dessus de la hauteur maximale) → `suspended`, motif `out_of_range` ; `6`, `;`, `4`, `<`, `>`,
  `?` (limites d'axe, moteurs coupés, parc, erreur de monture) → `released`, avec le motif relu ;
  `7` (un axe de guidage occupé : un déplacement ou une impulsion courait) → attendre le guidage relu
  à 0, puis un nouvel essai, au plus `‹N centrages›` ; `5` → S68.
- *N'émet pas* : aucun `:MS#` pendant un goto relu (contrat § 4.8) ; aucun second `:MS#` sans
  relecture.
- *Revient en* : `suspended` ou `released`, ou `recentering` au nouvel essai.
- *Cible* : gardée (`1`, `8`, `7`), lâchée (les autres).
- *Laisse* : la cible de la carte, celle de l'autre client, restaurée par le sync (contrat § 6.2) ;
  tout refus remet l'état de goto à « aucun » (contrat § 4.8).
- *Preuve* : `tenue_s65_goto_refuse_sous_l_horizon`, `tenue_s65_goto_refuse_axe_occupe` (la suite,
  la tenue) ; la part de la liaison, la réponse de `:MS#` décodée, chaque code du contrat § 4.8 :
  `deg_s65_reponse_de_ms_decodee` ; une spirale relue, aucun `:MS#` (contrat § 6.3, étape 1) :
  `deg_s65_ms_refuse_pendant_une_spirale`.

**S66 — L'arrivée tarde.** Le goto relu en cours au-delà de `‹durée max d'un goto›`.
- *Source* : contrat § 6.3, étape 3 ; G2.
- *Détecte* : l'octet 0 bit 1 ou l'octet 100 bits 5-7 encore à 1 à la borne.
- *Fait* : `suspended`, cible gardée, « goto trop long » dit ; relit jusqu'à la fin du goto, sans
  rien émettre. **Pas de `:Q#`** : il laisserait un arrêt en attente (F12 ; [proposition 4]).
- *N'émet pas* : `:Q#` ; aucune pose de décalage de vitesse pendant le goto relu.
- *Revient en* : `suspended`, motif `mount_busy` (le goto court encore), puis le grand écart à son
  étape 4 à l'arrivée relue.
- *Cible* : gardée.
- *Laisse* : le goto, qui va à son terme.
- *Preuve* : `tenue_s66_arrivee_trop_longue` ; la part de la liaison, le goto suivi à ses lectures,
  son arrivée publiée, jamais `:Q#` : `deg_s66_arrivee_suivie_et_publiee_sans_q` ; [essai D9].

**S67 — L'arrivée n'est pas centrée.** L'écart reste au-delà de `‹écart reprise›` après l'arrivée,
`‹N centrages›` fois.
- *Source* : le grand écart, étape 5.
- *Détecte* : l'écart des résolutions retenues à l'étape 4.
- *Fait* : passe au continu quand même ; « centrage impossible » dit ; la tenue rattrape à la borne.
- *N'émet pas* : aucun goto de centrage au-delà de `‹N centrages›` pour cette cible.
- *Revient en* : `holding`, avec le signal.
- *Cible* : gardée.
- *Laisse* : la monture qui suit, son décalage de vitesse sous `‹borne›`.
- *Preuve* : `tenue_s67_centrage_impossible_puis_continu` (banc hôte, modèle de carte faux) ; la part
  de la liaison, l'écart de la position relue à la cible, publié à l'arrivée sans être jugé :
  `deg_s67_ecart_a_l_arrivee_publie`.

**S68 — Un goto sur un goto.** Un `:MS#` de la raquette pendant le goto de centrage, ou l'inverse.
- *Source* : contrat § 4.8 (le code `5`, l'arrêt qu'il laisse) ; [carte 9] ; [proposition 3].
- *Détecte* : le relais, l'état relu avant de passer la trame ; la liaison, l'état relu avant son
  `:MS#` (contrat § 6.3, étape 1).
- *Fait* : celui de la raquette, le relais répond `5` sans l'envoyer [proposition 3] ; celui de
  Cyclops ne part pas. Reste la fenêtre entre cette lecture et le `:MS#` (R6).
- *N'émet pas* : `:MS#` sur un goto relu.
- *Revient en* : `goto` ou `recentering` : le goto en cours va à son terme.
- *Cible* : celle du goto en cours (contrat § 13.2).
- *Laisse* : R6, inchangé.
- *Preuve* : `deg_s61_goto_raquette_pendant_un_goto_repond_5` (le relais, 1c) ;
  `deg_s68_centrage_ne_part_pas_sur_un_goto_relu`.

**S69 — Le goto de centrage arrêté par la raquette.** `:Q#` relayé pendant un goto vers la cible de
Cyclops.
- *Source* : [proposition 7] ; F12.
- *Détecte* : le lâcher que publie la liaison (`handset_gesture`, classe `drop`).
- *Fait* : `released`, « reprise de main » dit ; R-lâcher.
- *N'émet pas* : aucun goto vers cette cible ; aucun `:Q#`.
- *Revient en* : `released`.
- *Cible* : lâchée.
- *Laisse* : **un arrêt peut rester en attente** (F12) : le goto suivant, de n'importe qui, s'arrête
  dès son départ. Le prochain goto de centrage de Cyclops, pour une nouvelle cible, peut donc finir
  aussitôt, loin d'elle : la tenue le reconnaît (goto relu fini, écart inchangé) et **le relance une
  fois**, l'arrêt consommé [arbitrage de l'architecte, 2026-10-17, E11-10].
- *Preuve* : `proposition_07_a_q_during_a_goto_lets_go` (le lâcher publié, 1c) ;
  `tenue_s69_q_de_la_raquette_lache`, `tenue_s69_goto_suivant_arrete_relance_une_fois`.

**S70 — Les gotos d'OPM par `:MS#`.** Le contrat permet `:MS#` pour certains gotos d'OPM (§§ 6.6,
6.7).
- *Source* : § 0 (« Les gotos d'OPM ») ; §§ 5.7, 5.8.
- *Détecte* : comme S65, S66 et S68 : la réponse de `:MS#`, puis `:GXAS#` (le goto relu, son
  arrivée, sa durée).
- *Fait* : S65, S66 et S68 s'appliquent ; aucun décalage de vitesse pendant une procédure (S98). Ce
  qui est propre à une séance (une étoile, l'abandon) reste aux §§ 5.7 et 5.8.
- *N'émet pas* : aucun décalage de vitesse pendant la séance (S98) ; aucun `:MS#` de plus sur un
  goto relu en cours (S66).
- *Revient en* : l'état de la séance (§ 4.7).
- *Cible* : sans objet : une séance n'a pas de cible tenue.
- *Laisse* : comme S65 et S66.
- *Preuve* : `tenue_s70_goto_d_opm_par_ms_refuse_puis_trop_long` ; et celles d'OPM (point 5), avec
  `:MS#` en plus de `:MA#`.

#### Le décalage de vitesse : pose, relecture, annulation

**S71 — La relecture ne montre pas le décalage de vitesse posé.** `:SXRr` et `:SXRd` ont répondu `1`,
mais l'octet 68 ou 76 ne vaut pas, au bit près, ce que la pose a dû y laisser (contrat § 6.4).
- *Source* : contrat § 6.4 ; G1 ; un autre client entre la pose et la relecture ; une trame altérée
  (S09) ; un résidu.
- *Détecte* : la relecture de l'opération ; son propriétaire n'est pas Cyclops.
- *Fait* : une nouvelle pose, une fois ; si la relecture diffère encore, S76 : `suspended`, motif
  `tracking_rate_changed`. [I] La relecture ne distingue pas un autre client d'une trame altérée
  deux fois : les deux se traitent comme le décalage d'un autre.
- *N'émet pas* : une troisième pose de la même valeur.
- *Revient en* : `holding`, ou `suspended` (`tracking_rate_changed`).
- *Cible* : gardée.
- *Laisse* : ce que la relecture montre.
- *Preuve* : `deg_s71_relecture_differente_repose_une_fois`.

**S72 — `:SXRd` répond `0`.** La carte n'a pas la compensation sur deux axes
(`Command_SX.cpp:305-322`).
- *Source* : contrat § 4.10 ; H3. En alt-az, la compensation est forcée sur deux axes au démarrage
  (`EEPROM.cpp:246-249`) : `0` n'y vient pas. Sur une équatoriale, la compensation « AD seule » est
  le cas normal (`EEPROM.cpp:250-254`) : le type de monture ne bloque rien (H3), la pose part, et
  `0` vient. Compensée sur deux axes (`:T2#`, `Command_T.cpp:99-110`), une équatoriale accepte la
  pose, relue comme en alt-az [test
  `pose_sur_allemande_compensee_sur_deux_axes_relue_comme_en_alt_az`]. La sémantique des
  décalages de vitesse y est vérifiée en alt-az ; non vérifiée en équatoriale (contrat H3,
  « Limite de vérification ») : une limite de vérification, pas un refus.
- *Détecte* : la réponse `0` de `:SXRd`.
- *Fait* : **pas de tenue sur l'AD seule, pour l'instant** [arbitrage de l'architecte, 2026-10-17,
  E11-11 : la cible est le Dobson alt-az ; garder ouvert sans élargir] : `suspended`, motif
  `dec_not_compensated` (« Dec non compensée »), dit ; R-suspendre. La loi de la tenue n'écrit rien
  qui suppose deux colonnes de la réponse là où une suffirait, pour que l'AD seule puisse s'ajouter
  plus tard.
- *N'émet pas* : aucune nouvelle pose tant que le motif tient.
- *Revient en* : `suspended` (`dec_not_compensated`).
- *Cible* : gardée.
- *Laisse* : rien de Cyclops : la liaison a remis ρ à zéro dans l'opération même (contrat § 6.4,
  étape 2).
- *Preuve* : `deg_s72_sxrd_refuse_sur_equatoriale` (une allemande compensée sur l'AD seule) ;
  sur deux axes, `pose_sur_allemande_compensee_sur_deux_axes_relue_comme_en_alt_az`.

**S73 — Le suivi est arrêté.** L'octet 0 bit 0 relu à 0 : le décalage de vitesse est sans effet
(`MountQueriesTracking.cpp:140-145`).
- *Source* : contrat §§ 4.9, 6.4 ; [proposition 5], et son complément ; S23.
- *Détecte* : l'octet 0 bit 0 ; un `:Td#` relayé (`handset_gesture`, `tracking`).
- *Fait* : `suspended`, motif `tracking_stopped` (« suivi arrêté ») ; R-suspendre : le décalage de
  vitesse annulé, pour qu'il ne s'applique pas d'un coup quand l'utilisateur relance le suivi
  (contrat § 4.9 : il est gardé, et s'applique au redémarrage du suivi). La tenue reprend quand le
  suivi est relu actif, sa commande repartant de l'anticipation de la dérive.
- *N'émet pas* : rien qui relance le suivi, ni `:MS#`, ni `:CM#` ([proposition 5]).
- *Revient en* : `suspended` (`tracking_stopped`), puis `holding`.
- *Cible* : gardée.
- *Laisse* : le suivi arrêté, comme l'a voulu l'utilisateur ou la sécurité.
- *Preuve* : `tenue_s73_td_suspend_puis_reprend`.

**S74 — Le mode relu ne suit pas.** Après une pose, l'octet 0 bits 2-3 ≠ 3 ; après l'annulation,
≠ 0.
- *Source* : contrat § 6.4 ; `MountQueriesTracking.cpp:172-173`.
- *Détecte* : la relecture de l'opération.
- *Fait* : S71 si les valeurs diffèrent aussi ; sinon journalisé, sans effet sur la tenue : [I] le
  mode n'agit pas sur les vitesses, `computeTrackingRate` ne le lit pas
  (`MountQueriesTracking.cpp:170-193`).
- *N'émet pas* : aucune pose pour le mode seul.
- *Revient en* : la phase d'avant.
- *Cible* : sans effet.
- *Laisse* : rien de plus.
- *Preuve* : `deg_s74_mode_relu`.

**S75 — Le décalage de vitesse effacé par la raquette ou un autre client.** `:TQ#`, `:TS#`, `:TL#`,
`:TT#`, `:TR#`, `:T+#`, `:T-#` ; un réglage moteur qui recalcule les rapports.
- *Source* : contrat § 4.9 (« Ce qu'un autre client peut y faire ») ; contrat § 13.2 (le suivi :
  relayé, la cible et le décalage œil–tube gardés) ; `MountQueriesTracking.cpp:412-449`.
- *Détecte* : relayé, le geste classé (`handset_gesture`, `tracking` ou `settings`) ; sur l'USB, la
  relecture (zéro, ou la vitesse en angle horaire d'une base solaire ou lunaire).
- *Fait* : **option A** [arbitrage de l'architecte, 2026-10-17, E11-6] : `suspended`, motif
  `tracking_rate_changed` (« vitesse de suivi changée »), cible gardée ; R-suspendre est déjà fait
  par l'autre. La tenue reprend sur une action de l'utilisateur (« Tenir ») ou une nouvelle cible :
  « un seul contrôleur du suivi ». Après un réglage moteur, la réponse de la visée repart de la
  réponse nominale.
- *N'émet pas* : aucune pose avant l'action de l'utilisateur.
- *Revient en* : `suspended` (`tracking_rate_changed`).
- *Cible* : gardée.
- *Laisse* : la vitesse de suivi que l'utilisateur a choisie.
- *Preuve* : `tenue_s75_tl_relaye_pendant_une_tenue`.

**S76 — Le décalage de vitesse remplacé par un autre client.** `:ST…#`, `:SXRh,…#`, un autre
`:SXRr`/`:SXRd`, sur l'USB : la relecture montre une valeur non nulle qui n'est pas celle de
Cyclops.
- *Source* : contrat §§ 4.9, 6.4 (le propriétaire) ; S24 (« les vitesses de l'autre client,
  intactes ») ; étude E10 § 5.3 (un seul contrôleur du suivi).
- *Détecte* : le propriétaire relu, « un autre client » ; la liaison efface sa marque (contrat
  § 6.4).
- *Fait* : `suspended`, motif `tracking_rate_changed` ; aucune nouvelle pose ; le dire. La reprise
  vient d'une action de l'utilisateur, qui accepte alors de remplacer le décalage de l'autre.
- *N'émet pas* : aucune pose par-dessus celle d'un autre client ; aucune annulation de la sienne
  (contrat § 6.4), hors R14 : posée pendant une perte de session, la marque là, elle est annulée à
  la réouverture.
- *Revient en* : `suspended` (`tracking_rate_changed`).
- *Cible* : gardée.
- *Laisse* : le décalage de vitesse de l'autre client.
- *Preuve* : `deg_s76_decalage_d_un_autre_client`.

**S77 — L'écrêtage de la carte.** Une vitesse d'axe au-delà de ±16 fois le sidéral.
- *Source* : contrat § 4.9 ; `MountQueriesTracking.cpp:166-167` ; [carte 10], [carte 19].
- *Détecte* : la géométrie prévoit une vitesse d'axe au-delà de `‹vitesse d'axe max›` (Cyclops
  connaît la hauteur de sa visée, le lieu et l'heure) ; la réponse mesurée s'effondre sur un axe.
- *Fait* : continue, sous sa borne, « zénith » dit ; l'estimation de la dérive et de la réponse est
  gelée tant que la prévision dit l'écrêtage. [I] La carte seule y est écrêtée aussi : personne ne
  fait mieux.
- *N'émet pas* : rien de plus que la tenue.
- *Revient en* : `holding`, avec le signal.
- *Cible* : gardée.
- *Laisse* : la monture écrêtée, comme sans Cyclops.
- *Preuve* : `tenue_s77_passage_pres_du_zenith` (banc hôte) ; [carte 10], [carte 19].

**S78 — Une valeur non finie ou hors bornes demandée.**
- *Source* : contrat § 4.9 (« C'est à l'encodeur de Cyclops de borner, et de refuser tout ce qui
  n'est pas fini ») ; contrat § 6.4, étape 0.
- *Détecte* : la liaison, à la requête.
- *Fait* : la liaison refuse — `bad_request` si ρ ou δ n'est pas fini, `out_of_range` au-delà de
  `‹borne›` — et rien ne part ; la boucle, qui borne avant, journalise une erreur interne, et la
  tenue passe `suspended`, motif `holding_impossible`, R-suspendre.
  *Remplace « le pointage, qui borne avant, journalise une erreur interne et suspend » : la boucle
  demande la pose, et la borne [décision 1, #341 ; contrat de la conduite § 12, E7].*
- *N'émet pas* : aucune trame.
- *Revient en* : `suspended` (`holding_impossible`).
- *Cible* : gardée.
- *Laisse* : le décalage de vitesse d'avant, annulé par R-suspendre.
- *Preuve* : `deg_s78_nan_refuse_rien_ne_part`.

#### Les résidus de trame (contrat § 2.6)

**S79 — Un `:SXRr,` ou `:SXRd,` tronqué, de 0 à 15 chiffres.**
- *Source* : contrat § 2.6 et § 4.9 (la forme canonique, octet 0 à 0xff).
- *Détecte* : la réponse au `#` de l'ouverture (`1`, F6), puis la relecture.
- *Fait* : au `#`, le décalage de vitesse retombe à 0 (la lecture de repli de `strtod`) : rien de
  pire que sans Cyclops. La liaison efface sa marque (zéro relu). La boucle vivante repose à sa
  mise à jour suivante (R-relu).
  *Remplace « Le pointage vivant repose » [décision 1, #341 ; contrat de la conduite § 12,
  E7].*
- *N'émet pas* : rien de plus.
- *Revient en* : `holding`.
- *Cible* : gardée.
- *Laisse* : un décalage de vitesse nul.
- *Preuve* : `deg_s79_residu_sxr_tronque`.

**S80 — Un `:SXR…,` complet, sans son `#`.**
- *Source* : contrat § 2.6.
- *Détecte* : la réponse au `#` de l'ouverture, puis la relecture : la valeur voulue.
- *Fait* : le décalage de vitesse voulu, posé en retard au `#` de l'ouverture. La marque le
  reconnaît (contrat § 6.4, « À l'ouverture ») : il est annulé, relu, la marque effacée, même si la
  même liaison l'avait posé et que son bail court encore [arbitrage de l'architecte, 2026-10-17,
  E11-5] ; la boucle, si elle vit, repose (S85, S88).
- *N'émet pas* : rien d'autre que l'annulation, avant que la boucle ne repose.
  *Remplace « le pointage, s'il vit, repose » et « avant que le pointage ne repose » [décision 1,
  #341 ; contrat de la conduite § 12, E7].*
- *Revient en* : `holding`, ou la suite de S83 à S85.
- *Cible* : gardée si le pointage vit.
- *Laisse* : rien de Cyclops, une fois le bail ou la marque passés.
- *Preuve* : `deg_s80_residu_sxr_complet`.

**S81 — Un `:SXRr` ou `:SXRd` sans sa virgule.** La trame coupée après son cinquième octet.
- *Source* : contrat § 2.6 : « valeur indéterminée », la carte lit le reste de la commande
  précédente.
- *Détecte* : la marque, à l'ouverture, et un décalage de vitesse relu qui n'est pas la dernière
  pose.
- *Fait* : avec la marque, **tout décalage de vitesse relu est celui de Cyclops**, et la liaison
  l'annule [arbitrage de l'architecte, 2026-10-17, E11-2]. Sans la marque (le Pi a redémarré) :
  S86.
- *N'émet pas* : rien d'autre que l'annulation.
- *Revient en* : `holding` si le pointage vit (la boucle repose), `none` sinon.
  *Remplace « (il repose) » [décision 1, #341 ; contrat de la conduite § 12, E7].*
- *Cible* : gardée si le pointage vit.
- *Laisse* : avec la marque, rien ; sans, S86.
- *Preuve* : `deg_s81_residu_sans_virgule_annule_a_l_ouverture`.

**S82 — Un `:MS` sans son `#`.**
- *Source* : contrat § 2.6 ; S10, F6.
- *Détecte* : la réponse au `#` de l'ouverture, `0` (un goto lancé) ou un refus, et la relecture.
- *Fait* : le goto part en retard au `#` de l'ouverture, vers la cible du moment (celle que Cyclops
  tenait, ou celle d'un autre client) ; la liaison publie la réponse et sa classe (S10). Le pointage
  vivant le traite comme son goto de centrage (le grand écart, étape 3) ; redémarré, il ne tient rien
  (architecture, Q2), et ne fait rien.
- *N'émet pas* : aucun `:MS#` sur le goto relu.
- *Revient en* : `recentering` si le pointage vit ; `none` sinon.
- *Cible* : gardée si le pointage vit.
- *Laisse* : un goto vers la cible de la carte, qui n'est pas pire que la cible voulue.
- *Preuve* : la réponse classée, comme pour `:MA` : `deg_s10_residu_ma_rejoue` (1b) ;
  `tenue_s82_goto_en_retard_a_l_ouverture`.

#### Cyclops figé ou redémarré avec un décalage de vitesse appliqué

**S83 — La boucle se fige, ou meurt, avec un décalage de vitesse appliqué.**
- *Source* : S34, S35 ; architecture, Q8 ; par analogie, Q6 (« canal perdu, touches relâchées ») et
  le garde-fou de `move` (contrat § 13.1, 0,5 s).
- *Détecte* : la liaison, **le bail du décalage de vitesse expiré** : aucune pose de la boucle
  depuis `‹bail décalage›`.
- *Fait* : la liaison annule le décalage de vitesse s'il est relu le sien (contrat § 6.4), relit,
  efface sa marque, et publie l'expiration [arbitrage de l'architecte, 2026-10-17, E11-1]. Le
  superviseur tue et relance la boucle figée (Q8), qui repart sans référence (Q2).
- *N'émet pas* : la boucle relancée ne reprend aucun décalage de vitesse qu'elle n'a pas posé.
- *Revient en* : `none`. Ce que le pointage, s'il vit, fait de sa cible quand la boucle seule est
  relancée vient avec leur interface, à écrire (`plans/architecture-fonctionnelle.md` § 5).
- *Cible* : perdue (comme S62) ; de même.
- *Laisse* : la carte seule, en sidéral ; la monture a dérivé d'au plus `‹borne›` × `‹bail
  décalage›` (R13).
- *Preuve* : `deg_s83_bail_expire_annule`.

*Remplace, dans le titre, Détecte, Fait et N'émet pas, « Le pointage se fige », « du pointage »,
« le pointage figé, qui repart sans cible », « le pointage relancé » ; et Revient en et Cible, qui
supposaient que le processus relancé tenait la cible : celui qui pose le décalage de vitesse est la
boucle [décision 1, #341 ; contrat de la conduite § 12, E7]. Le numéro et le nom du test ne changent
pas.*

**S84 — La boucle redémarre avant l'expiration du bail.**
- *Source* : S83 ; architecture, Q2.
- *Détecte* : la liaison, un client qui se reconnecte ; rien ne renouvelle le bail.
- *Fait* : la boucle ne tient aucune référence (Q2) et ne renouvelle rien ; le bail expire : S83.
- *N'émet pas* : aucune pose de la boucle relancée.
- *Revient en* : `none`, sous la réserve de S83 : ce que le pointage fait alors de sa cible vient
  avec leur interface.
- *Cible* : perdue ; de même.
- *Laisse* : comme S83.
- *Preuve* : `deg_s84_pointage_relance_ne_renouvelle_pas`.

*Remplace « Le pointage redémarre », « le pointage ne tient aucune cible », « du pointage relancé »,
et Revient en et Cible sans réserve [décision 1, #341 ; contrat de la conduite § 12, E7]. Le nom du
test ne change pas.*

**S85 — La liaison se fige ou meurt avec un décalage de vitesse appliqué.**
- *Source* : architecture, Q8 ; S62 ; la marque de séance (§ 4.7), écrite avant la trame, dont la
  marque « en vol » reprend le motif.
- *Détecte* : le superviseur, le signe de vie manquant (`7_Docs/contrat-socket-liaison.md` § 7) ; à
  l'ouverture de la nouvelle liaison, la marque « en vol » sous `/run`, et le décalage de vitesse
  relu.
- *Fait* : la marque est écrite **avant** chaque pose, effacée quand la relecture ne montre plus de
  décalage de vitesse de Cyclops (contrat § 6.4) [arbitrage de l'architecte, 2026-10-17, E11-2]. À
  l'ouverture, avec la marque : annuler, relire, effacer la marque, publier. La boucle, si elle vit,
  repose à sa mise à jour suivante : son bail est neuf. **Une annulation qui échoue reste due**
  (contrat § 6.4, « À l'ouverture ») : la liaison la retente au plus une fois par `‹période de
  reprise›`, sans plafond, jusqu'à zéro relu ou une pose de Cyclops ; tant qu'elle court, tout
  décalage non nul relu est le sien — la valeur de l'ouverture que la liaison relancée ne reconnaît
  pas, une annulation à moitié faite — et la marque reste ; tuée et relancée encore, la liaison la
  retrouve à son ouverture suivante [décision de l'architecte, #395].
- *N'émet pas* : rien d'autre que l'annulation, ou ses tentatives, avant que la boucle ne repose.
  *Remplace « Le pointage, s'il vit, repose » et « avant que le pointage ne repose » [décision 1,
  #341 ; contrat de la conduite § 12, E7].*
- *Revient en* : `holding` si le pointage et la boucle vivent.
  *Remplace « `holding` si le pointage vit » : c'est la boucle qui repose le décalage de vitesse
  [décision 1, #341 ; contrat de la conduite § 12, E7].*
- *Cible* : gardée si le pointage vit.
- *Laisse* : la dérive pendant le gel et la relance : `‹borne›` × (délai du superviseur +
  ouverture) au plus (R13).
- *Preuve* : `deg_s85_liaison_relancee_annule_le_decalage_marque` ; l'annulation due :
  `deg_s85_le_jugement_du_proprietaire_ne_defait_pas_l_obligation`,
  `deg_s85_l_obligation_survit_a_la_relance_de_la_liaison`.

**S86 — Le Pi redémarre, ou s'éteint, avec un décalage de vitesse appliqué.**
- *Source* : `/run` est perdu quand le Pi s'éteint (`7_Docs/contrat-socket-liaison.md` § 8 ;
  architecture, Q5) ; la carte garde le décalage de vitesse tant que rien ne le remplace (contrat
  § 4.9).
- *Détecte* : à la première ouverture de la nouvelle liaison, sans marque, un décalage de vitesse
  non nul relu.
- *Fait* : **la signature de δ** [arbitrage de l'architecte, 2026-10-17, E11-3]. Pendant une tenue,
  Cyclops ne pose jamais δ = 0 exactement, mais la plus petite valeur canonique non nulle (contrat
  § 4.10) : un δ relu dont l'octet 0 vaut 0xff est tenu pour celui de Cyclops, et il est annulé, en
  le disant. Un autre décalage de vitesse non nul est celui d'un autre client : laissé, et dit.
  **Une annulation par la signature qui échoue reste due**, sous la signature (contrat § 6.4) :
  la liaison écrit alors la marque, qui la porte au-delà de la première ouverture — la seule où la
  signature joue —, et la retente au plus une fois par `‹période de reprise›` ; une session perdue
  puis rouverte l'annule encore [décision de l'architecte, #395].
- *N'émet pas* : aucune annulation d'un décalage de vitesse sans la signature, hors celle qui
  reste due (*Remplace « sans la signature. » [#395]*).
- *Revient en* : `none` : le pointage redémarré ne tient rien.
- *Cible* : perdue.
- *Laisse* : la dérive pendant que le Pi est absent, `‹borne›` au plus (R13) ; et R12, le décalage
  d'un autre client annulé, une fois sur 256. La marque durable, quand la partition inscriptible
  existera, fermera R12.
- *Preuve* : `deg_s86_pi_redemarre_decalage_signe_annule`,
  `deg_s86_pi_redemarre_decalage_d_un_autre_laisse` ; l'annulation due :
  `deg_s86_l_annulation_ratee_par_la_signature_est_retentee`,
  `deg_s86_l_obligation_survit_a_la_perte_de_session_par_la_signature`.

**S87 — La carte redémarre pendant une tenue.**
- *Source* : contrat § 4.9 (le décalage de vitesse perdu au redémarrage) ; S57 ; [proposition 12].
- *Détecte* : comme S57.
- *Fait* : `released`, « monture redémarrée » ; la liaison efface sa marque : la carte n'a plus de
  décalage de vitesse.
- *N'émet pas* : rien qui relance le suivi (S57).
- *Revient en* : `released`.
- *Cible* : lâchée.
- *Laisse* : l'état de redémarrage (F4).
- *Preuve* : `deg_s87_marque_effacee_carte_redemarree` (K4), `tenue_s87_carte_redemarree_lache` (K7) ;
  le redémarrage pendant une tenue, nommé par S57 : `deg_s57_alimentation_coupee_en_tenue` (point 3).

**S88 — La session perdue pendant une tenue.** La monture muette (S56).
- *Source* : S56 ; contrat § 6.4 (« À l'ouverture »).
- *Détecte* : la perte de session.
- *Fait* : `suspended`, motif `mount_mute` ; cible gardée (S56). L'annulation de R-suspendre ne peut
  pas partir : le décalage de vitesse reste dans la carte. À la réouverture, la liaison le relit et,
  la marque présente, l'annule, que le bail ait expiré ou non (R-suspendre ; contrat § 6.4, « À
  l'ouverture ») [arbitrage de l'architecte, 2026-10-17, E11-5]. Une annulation de la réouverture
  qui échoue — la réponse de `:SXRr` invalide ou perdue, ρ à 0 et δ intact ; `:SXRd` coupé — reste
  due, portée par la marque : la liaison la retente au plus une fois par `‹période de reprise›`,
  sans plafond, jusqu'à zéro relu ou une pose de Cyclops, et la dit (contrat § 6.4)
  [décision de l'architecte, #395]. La tenue repart ensuite à la
  première résolution valide, par une nouvelle pose, ou par le grand écart si l'écart est grand et
  que la dérive du décalage posé l'explique ; un grand écart que rien n'explique (le tube bougé
  pendant la perte) est S90, relocalisé sans mouvement. Le
  décalage n'est pas gardé quand la perte est plus courte que `‹bail décalage›` [arbitrage de
  l'architecte, 2026-10-18] (« Ce qui a été arbitré »).
  *Remplace « ou par le grand écart si l'écart est grand » seul : aucun grand mouvement automatique
  ne répond à un écart que rien n'explique (« Le grand écart », la règle).*
- *N'émet pas* : aucune pose renvoyée avant la réouverture (D4), ni avant l'annulation relue. Une
  pose qui arrive malgré tout pendant l'annulation due la remplace par son bail neuf : la liaison
  n'annule pas la pose qu'elle vient de faire.
- *Revient en* : `suspended` (`mount_mute`), puis `holding`, `recentering`, ou `suspended`
  (`unexplained_shift`).
- *Cible* : gardée.
- *Laisse* : la dérive d'un décalage de vitesse posé pendant la perte (R13) ; R14, le décalage qu'un
  autre client a posé pendant la perte, annulé avec la marque.
- *Preuve* : la part de la liaison, le décalage marqué annulé à la réouverture, bail courant ou non :
  `deg_s88_session_perdue_decalage_marque_annule_a_la_reouverture` (K4) ;
  `tenue_s88_session_perdue_puis_reprise` (K7) ; l'annulation due :
  `deg_s88_l_annulation_ratee_a_l_ouverture_est_retentee`,
  `deg_s88_l_obligation_survit_a_la_perte_de_session_avec_la_marque`,
  `deg_s88_une_pose_met_fin_a_l_obligation`,
  `deg_s88_les_retentatives_ont_une_cadence_pas_de_plafond`.

#### Le ciel

**S89 — Le ciel perdu en cours de tenue.** Pas de résolution valide : nuage, fiente sur l'objectif,
caméra absente, solveur muet, trame trop vieille (S91), résolution écartée (S90).
- *Source* : la spec de l'atelier, § Le niveau d'exigence, corrigée le 2026-10-24 : « Sans mesure
  valide, Cyclops ne corrige pas sur le ciel. L'anticipation d'une fiche valide continue » ; le
  niveau 2 de la dégradation, « avec la fiche, l'anticipation joue sans ciel » (architecture
  fonctionnelle de l'atelier § 7) ; [H 2026-10-24] ; `plans/survie.md` § 5.1 ; architecture (le
  solveur publie « pas de trame ») ; les motifs `no_solve`, `camera_absent`.
- *Détecte* : aucune résolution valide depuis la dernière retenue ; à `‹aveugle max›`, le ciel
  perdu ; puis, à l'aveugle, la validité de chaque terme anticipé, à chaque pose.
- *Fait* :
  - jusqu'à `‹aveugle max›`, la commande reste, reposée à chaque `‹période tenue›` pour son bail ;
  - **à `‹aveugle max›`, la contre-réaction se coupe** — on ne corrige pas sur une mesure qu'on n'a
    pas — et la tenue passe **à l'aveugle**, `blind`, avec le motif du solveur. La boucle pose, à
    chaque `‹période tenue›`, **l'anticipation de la fiche** : la commande que prédisent ses termes
    valides (contrat de la fiche § 9, la ligne de la boucle) sur l'angle moteur relu (contrat
    § 3.2). **Chaque pose renouvelle le bail** (contrat § 6.4) : une boucle morte le laisse expirer,
    aveugle ou non (S83). Ce que la loi fait sans ciel de son estimation de la dérive propre de la
    carte est à sa loi (K7) ; cette estimation ne tient jamais seule la phase `blind` ;
  - **aucun délai n'arrête l'anticipation : seule une perte de validité**, terme par terme. Un terme
    cesse de s'anticiper quand :
    - la configuration lue de la carte change (`configuration_changed`,
      `7_Docs/contrat-socket-liaison.md` § 3.2 ; #370) et le sort de son domaine (contrat de la
      fiche § 5.5) ;
    - la carte redémarre (S87 : la cible lâchée) ;
    - l'angle moteur n'est plus connu (contrat § 3.2) : une perte de session, pendant laquelle une
      réécriture de `pos` par un autre client ne se mesure pas [I] ;
    - la fiche n'a pas le terme (`not_measured`, `not_identifiable`, ou pas de fiche : contrat de la
      fiche § 9), ou il est douteux (« L'écart inexpliqué », étape 3) ;
    - il quitte son domaine de validité (contrat de la fiche § 5.5) ;
  - **sans terme qui s'anticipe** — pas de fiche, ou le dernier terme valide perdu —, c'est la carte
    seule, réglée (le niveau 1) : R-suspendre, le décalage de vitesse annulé et relu, `suspended`
    avec le motif du solveur, cible gardée ;
  - **au retour du ciel**, de `blind` ou de `suspended`, l'écart est jugé à la première résolution
    valide : sous `‹écart goto›`, le continu ; au-delà, sur `‹N écart›` résolutions, le grand écart
    s'il est expliqué, S90 sinon (« Le grand écart »).
  [I] Un choc sous un nuage ne se voit qu'au retour du ciel : l'anticipation d'ici là peut
  tourner sur une phase devenue fausse, son tort borné par `‹borne›` ; un capteur sur le tube le
  verrait (`plans/survie.md` § 5.4, l'option gardée ouverte).
- *N'émet pas* : aucun goto ni sync sans résolution valide (G3) ; aucune contre-réaction sans
  résolution valide ; aucune anticipation d'un terme hors de sa validité, ou douteux.
- *Revient en* : `holding`, puis `blind` (`no_solve`, `camera_absent`) tant qu'un terme s'anticipe,
  puis `suspended` (`no_solve`, `camera_absent`) sans lui ; au retour du ciel, `holding`,
  `recentering` ou `suspended` (`unexplained_shift`).
- *Cible* : gardée.
- *Laisse* : à l'aveugle, l'anticipation posée, sous `‹borne›`, et son bail ; sans fiche valide, la
  carte en sidéral.
- *Preuve* : `tenue_s89_nuage_puis_retour`, `tenue_s89_camera_absente` ;
  `tenue_s89_aveugle_sans_delai_tant_que_la_fiche_vaut` (la phase `blind` publiée, le bail renouvelé
  à chaque pose, aucune annulation au temps) ; `tenue_s89_configuration_changee_sans_ciel` (la fiche
  invalidée sans ciel : les termes sortis cessent, le dernier sorti annule et suspend) ;
  `tenue_s89_angle_moteur_perdu_arrete_l_anticipation` ; `tenue_s89_sans_fiche_annule_et_suspend`
  (à venir, la boucle).
*Remplace le Fait « puis l'anticipation seule ; à » un second délai (30 s) « le décalage de vitesse
annulé, `suspended` avec le motif du solveur, cible gardée. À la première résolution valide, le
grand écart décide : le continu, ou le goto » ; la Source « Sans caméra, Cyclops n'agit pas » ;
Revient en « `holding`, puis `suspended` » ; Laisse « la carte en sidéral » : sans ciel, Cyclops
continue sur la fiche, et un écart que rien n'explique ne fait plus de goto [H et A 2026-10-24 ;
`plans/survie.md` §§ 5.1, 5.4]. S89 datait du temps où la tenue n'était qu'une contre-réaction.*

**S90 — Une résolution aberrante, et l'écart que rien n'explique.** Valide pour le solveur, mais
un saut que le mouvement n'explique pas.
- *Source* : la loi de la tenue, ses gardes (étude E11 § 2.3) ; [H 2026-10-24] (« un gamin tape
  dans le tube et le fait tourner de 50° ») ; `plans/survie.md` §§ 2 (le FDIR : isoler par la
  cohérence dans le temps) et 5.4.
- *Détecte* : une innovation au-delà de `‹saut max›` : la résolution s'écarte de ce que prédisent
  les commandes relues (R-relu) et le modèle, sans qu'aucune commande sur le fil ne l'explique — ni
  un goto, un déplacement ou une impulsion relus (S92 à S95), ni un sync relayé (S97).
- *Fait* : écartée, elle ne nourrit pas l'estimation. `‹N écart›` de suite, cohérentes entre elles :
  c'est un vrai déplacement (un choc, une main sur le tube, une rafale), quelle qu'en soit la cause.
  - **sous `‹écart goto›`**, la tenue le prend : l'estimation repart de la position mesurée, et le
    continu le rattrape, sous `‹borne›` ; au-delà de `‹rattrapage max›`, l'alarme (« Le rattrapage
    trop long ») ;
  - **au-delà, c'est l'écart inexpliqué** (§ 5.11, « L'écart inexpliqué ») : la tenue suspendue,
    motif `unexplained_shift`, la cible gardée ; la carte recalée sur le ciel par un sync, sans
    aucun mouvement, si ses préconditions tiennent ; les termes de phase de la fiche douteux ; **le
    retour vers la cible sur la seule demande de reprise de l'utilisateur**.
  Il se voit en tenue, ou au retour du ciel (S89).
- *N'émet pas* : aucune bascule sur une seule résolution ; **aucun goto, ni rien qui bouge le tube,
  sans la demande de reprise** ; aucun sync sans résolution valide (G3).
- *Revient en* : `holding`, ou `suspended` (`unexplained_shift`), puis `recentering` sur la demande
  de reprise.
- *Cible* : gardée.
- *Laisse* : la carte recalée sur le ciel, sans décalage de vitesse, en sidéral ; ou, le sync
  impossible, la carte telle quelle, en sidéral.
- *Preuve* : `tenue_s90_saut_isole_ecarte`, `tenue_s90_petit_saut_rattrape_en_continu`,
  `tenue_s90_phase_douteuse_sans_anticipation` (à venir, la boucle) ;
  `tenue_s90_choc_relocalise_sans_mouvement` (aucune trame de mouvement : ni `:MS#`, ni `:MA#`, ni
  `:M…#` ; le sync relu ; `unexplained_shift` publié), `tenue_s90_choc_sync_impossible_rien_n_est_ecrit`,
  `tenue_s90_choc_au_retour_du_ciel`, `tenue_s90_reprise_sur_demande_seulement` (sans demande,
  rien ne bouge, quel que soit le temps passé ; la demande joue le grand écart de l'étape 1),
  `tenue_s90_reprise_refusee_sans_resolution` (à venir, le pointage).
*Remplace le Fait « c'est un vrai déplacement (un choc, une main sur le tube), et le grand écart » ;
Revient en « `holding`, ou `recentering` » ; Laisse « rien de plus » ; et la preuve
`tenue_s90_choc_puis_goto`, un nom de K7 que rien n'a écrit : le tube pivotait de lui-même vers la
cible, trois résolutions après le choc [H et A 2026-10-24 ; `plans/survie.md` § 5.4].*

**S91 — La latence anormale.** Une résolution arrive plus vieille que `‹âge max tenue›`.
- *Source* : la loi de la tenue (étude E11 § 2.6).
- *Détecte* : l'âge à l'arrivée (G3 ; contrat caméra/solveur § 2.4).
- *Fait* : écartée, comptée manquante (S89 si elles se suivent) ; la latence publiée.
- *N'émet pas* : aucune commande fondée sur elle.
- *Revient en* : `holding`.
- *Cible* : gardée.
- *Laisse* : rien de plus.
- *Preuve* : `tenue_s91_latence_au_dela`.

#### Les autres contrôleurs, les gestes de la raquette

**S92 — Une impulsion de guidage relue.** L'octet 3 bits 5-7 = 1 ou 2.
- *Source* : étude E10 §§ 5.2, 5.3 (la garde, motif `external_guiding`) ; la spec de l'atelier
  (« un seul contrôleur du suivi »).
- *Détecte* : l'état de guidage décodé et publié par la liaison (`mount.status.guiding`).
- *Fait* : `suspended`, motif `external_guiding` ; R-suspendre : le guideur guide le sidéral de la
  carte, sans le décalage de vitesse de Cyclops. La reprise après `‹N lectures sans guidage›`.
- *N'émet pas* : aucune pose pendant la suspension.
- *Revient en* : `suspended` (`external_guiding`), puis `holding`.
- *Cible* : gardée.
- *Laisse* : le guideur seul maître du suivi.
- *Preuve* : `tenue_s92_impulsion_relue_suspend`.

**S93 — Un déplacement relu qu'aucune source de Cyclops ne tient.** L'octet 3 bits 5-7 = 3 ou 4, sans
déplacement de la voie ni de la raquette : un client sur l'USB (`:Me#`, `:M1…#`).
- *Source* : S25 ; contrat § 13.2 (le recadrage).
- *Détecte* : le guidage relu, `handset.moving` vide, aucun `move` de la voie.
- *Fait* : comme S94 : **recadrer au relâché** [arbitrage de l'architecte, 2026-10-17, E11-8]. La
  règle de l'humain classe un geste par son effet sur le tube, pas par sa source. Un grand écart
  ensuite centre la cible recadrée, comme S94 le dit.
- *N'émet pas* : rien qui arrête le déplacement de l'autre client.
- *Revient en* : `holding`.
- *Cible* : recadrée.
- *Laisse* : le déplacement de l'autre client, intact.
- *Preuve* : `tenue_s93_deplacement_usb_recadre`.

**S94 — Un déplacement à la main pendant la tenue.** Le joystick de la raquette ou de l'écran.
- *Source* : contrat § 13.2 (« recadre ») ; la spec de l'atelier, § Pointage.
- *Détecte* : le geste classé `reframe` (1c), le guidage relu à 0 au relâché [test
  `a_move_released_is_a_reframe_once_the_guiding_is_read_at_zero`].
- *Fait* : pendant le déplacement, la contre-réaction coupée, l'anticipation gardée : le suivi
  continue sur l'axe déplacé (`Timer.cpp:177-182` ; `MountQueriesTracking.cpp:351-355`). Au relâché :
  la nouvelle cible est la position de la **première résolution valide dont la pose commence après**
  le guidage relu à 0 ; l'écart repart de zéro ; l'estimation de la dérive et de la réponse est
  gardée. **Cette cible est désormais celle de la tenue, et rien ne la pose sur la carte** : un grand
  écart ensuite la centre par « poser C, `:MS#`, restaurer T0 » (contrat § 6.3 ; « Le grand écart »,
  ci-dessus), jamais par un `:MS#` vers l'ancienne cible de la carte [H, 2026-10-18].
- *N'émet pas* : rien de plus que la tenue.
- *Revient en* : `holding`.
- *Cible* : recadrée ; le décalage œil–tube ne change pas.
- *Laisse* : rien de plus.
- *Preuve* : `tenue_s94_recadrage_au_relache` ; le goto de centrage vers la cible recadrée, T0
  restaurée à la carte : `deg_s94_centrage_vers_la_cible_recadree_restaure_t0`.

**S95 — Un goto en AD/Dec de la raquette pendant la tenue.**
- *Source* : contrat § 13.2 (« la cible de Cyclops ») ; la spec de l'atelier, § Pointage.
- *Détecte* : le geste classé `target` (1c), la cible relue (octets 52 à 67).
- *Fait* : au goto relu, contre-réaction coupée et décalage de vitesse annulé : la dérive estimée
  valait pour l'ancien pointage. À l'arrivée, la cible relue devient la cible ; l'acquisition (le
  grand écart, étapes 4 et 5), la dérive repartant de zéro et la réponse de la réponse nominale.
- *N'émet pas* : aucune pose pendant le goto relu.
- *Revient en* : `goto`, puis `holding`.
- *Cible* : la nouvelle.
- *Laisse* : le goto de la raquette.
- *Preuve* : `tenue_s95_goto_raquette_nouvelle_cible`.

**S96 — Un geste qui fait lâcher.** Goto en hauteur-azimut, retour maison, parc, spirale, séance
d'alignement de la raquette.
- *Source* : contrat § 13.2 ; [propositions 6, 8].
- *Détecte* : le geste classé `drop` (1c).
- *Fait* : `released`, le motif dit ; R-lâcher.
- *N'émet pas* : aucun goto vers l'ancienne cible.
- *Revient en* : `released`.
- *Cible* : lâchée.
- *Laisse* : le geste de la raquette ; aucun décalage de vitesse de Cyclops.
- *Preuve* : `tenue_s96_lacher_annule_le_decalage`.

**S97 — Un sync de la raquette pendant la tenue.** `:CM#`, `:CA#`, `:CU#` relayés.
- *Source* : contrat § 13.2 (relayé, la cible et le décalage œil–tube gardés).
- *Détecte* : le geste classé `relayed` (1c).
- *Fait* : la tenue continue ; la cible est sur le ciel, le sync ne la change pas. [I] Le sync change
  le modèle de la carte localement : la dérive et la réponse peuvent sauter ; la confiance dans la
  réponse est rouverte, la dérive réestimée.
- *N'émet pas* : rien de plus que la tenue.
- *Revient en* : `holding`.
- *Cible* : gardée.
- *Laisse* : le sync de la raquette.
- *Preuve* : `tenue_s97_sync_raquette_rouvre_l_estimation`.

**S98 — Une procédure de Cyclops pendant une tenue.** Une sync du décalage œil–tube, un recalage
d'OPM.
- *Source* : P10 et S24 (une vitesse autre que sidérale fait tomber P10) ; § 0.
- *Détecte* : la procédure demandée.
- *Fait* : **aucun décalage de vitesse pendant une procédure** [arbitrage de l'architecte,
  2026-10-17, E11-7] : annulé et relu avant sa première trame ; la tenue reprend après, par le grand
  écart si l'écart est grand et que la procédure, demandée par l'utilisateur, l'explique ; un écart
  que rien n'explique, S90.
  *Remplace « par le grand écart si l'écart est grand » seul (« Le grand écart », la règle).*
- *N'émet pas* : aucune trame de la procédure avant l'annulation relue.
- *Revient en* : `holding`, après la procédure.
- *Cible* : gardée.
- *Laisse* : ce que laisse la procédure (§§ 5.1 à 5.9).
- *Preuve* : `tenue_s98_sync_oeil_tube_pendant_une_tenue`.

**S99 — Le push-to relu.** L'octet 5 bit 2, pendant une tenue.
- *Source* : S16 ; étude E10 § 5.1 (en push-to, personne ne corrige le suivi) ; le mode Push-to et la
  ligne 7a de la table (`7_Docs/contrat-conduite.md` §§ 1, 5) [A 2026-10-24,
  `plans/machine-etats.md` § 9, E9].
- *Détecte* : l'octet 5 bit 2 ; la conduite passe de Service en Push-to (`mode_left`, `outcome`
  `push_to`).
- *Fait* : `released`, motif `push_to`, dit ; R-lâcher. La liaison annule aussi d'elle-même le
  décalage de la boucle, la part `rate_offset` passant à personne (SOCK § 4.8, cause `command`).
- *N'émet pas* : aucune pose ; aucun goto vers l'ancienne cible.
- *Revient en* : `released`, puis `none`. **Sa sortie** : la conduite reste en Push-to tant que la
  carte montre le push-to, puis passe en Repos (ligne 7b), ou y va par l'abandon (ligne 6) ; la
  tenue ne repart que sur une cible nouvelle, en Service (ligne 4), par sa phase `goto`. Elle ne
  reprend jamais l'ancienne cible : le tube repartirait contre le geste de l'utilisateur.
  *Remplace « `suspended` (`push_to`). C'est la vue de la tenue […] ; sa sortie : § 3.1, « Le
  push-to » — une cible nouvelle, en Service, par `goto` ; un push-to relu hors du mode Push-to, E9
  du contrat de la conduite », et le *Fait* « `suspended`, motif `push_to` ; R-suspendre » : E9 est
  tranché, un push-to relu met la conduite en Push-to et lâche la cible.*
- *Cible* : lâchée.
  *Remplace « gardée » : même raison.*
- *Laisse* : le push-to de l'utilisateur.
- *Preuve* : `tenue_s99_push_to`.

#### La tenue elle-même

**S100 — La tenue diverge.** L'écart croît sur `‹N divergence›` résolutions pendant que la commande
pousse contre lui, ou la commande reste à la borne plus de `‹durée saturation›` sans que l'écart
décroisse.
- *Source* : la loi de la tenue (étude E11 § 2.7 : une réponse estimée de signe faux, un modèle de
  carte très faux).
- *Détecte* : l'écart et la commande, sur la fenêtre. **Un rattrapage à la borne qui avance n'est
  pas une divergence** : l'écart décroît comme la borne le prévoit ; s'il dure au-delà de
  `‹rattrapage max›`, c'est l'alarme « le modèle n'explique plus » (§ 5.11, « Le rattrapage trop
  long »), pas S100.
- *Fait* : **une calibration de la réponse** (deux petits échelons de commande) : elle existe parce
  que cette situation en a besoin [arbitrage de l'architecte, 2026-10-17, E11-9] ; si elle ne suffit
  pas, le grand écart une fois — l'écart est celui de la commande de Cyclops, qu'elle explique ; un
  écart que rien n'explique est S90, vu avant (`‹N écart›` résolutions contre `‹N divergence›`) ; si
  la divergence revient, `suspended`, motif `holding_impossible` (« tenue impossible »),
  R-suspendre.
- *N'émet pas* : aucune pose au-delà de `‹borne›` ni de `‹Δu max›`.
- *Revient en* : `holding`, `recentering`, ou `suspended` (`holding_impossible`).
- *Cible* : gardée.
- *Laisse* : la carte en sidéral.
- *Preuve* : `tenue_s100_signe_faux_recalibre`, `tenue_s100_divergence_suspend` ;
  `tenue_s100_rattrapage_a_la_borne_n_est_pas_une_divergence`,
  `tenue_s100_rattrapage_trop_long_alarme_sans_goto` (à venir, la boucle).
*Remplace « ou la commande reste à la borne plus de `‹durée saturation›` » seul : `‹rattrapage max›`
ne coupe plus un long rattrapage par un goto, et l'ancien critère aurait fait de tout rattrapage de
plus de 30 s une divergence, puis un goto (le grand écart de S100) — le mouvement automatique que la
règle exclut (« Le grand écart »).*

**S101 — Une trame de la raquette pendant l'opération du décalage de vitesse.**
- *Source* : S60 ; F10 ; `7_Docs/contrat-socket-liaison.md` § 4.3.
- *Détecte* : rien : la trame attend.
- *Fait* : elle attend la fin de l'opération (deux poses et une relecture), son attente publiée. [I]
  À une opération par seconde, la tenue occupe le fil en permanence : [carte 22] la mesure, et
  [carte 17] s'allonge d'autant.
- *N'émet pas* : aucune trame du relais au milieu d'une opération.
- *Revient en* : la phase d'avant.
- *Cible* : selon le geste (contrat § 13.2).
- *Laisse* : rien de plus.
- *Preuve* : la mesure, [carte 22] ; aucun test n'en fixe la valeur.

#### Ce qui a été arbitré

**Une cible qui bouge sur le ciel** [H, 2026-10-17] (étude E11 § 11.1, tenue dans l'atelier,
`/home/projects.workshop/cyclops/etudes/E11-tenue-continue.md`) :
- **la Lune** relève du suivi brut de TeenAstro (la vitesse lunaire), hors de la tenue : sans étoile
  exploitable autour d'elle, pas de résolution, et sans résolution la tenue ne corrige rien sur le
  ciel : à l'aveugle tant qu'une fiche valide s'anticipe, suspendue sinon (S89) ; une
  vitesse lunaire posée à la raquette suspend (S75, option A, inchangé). Le décalage de vitesse
  de Cyclops ne remplace jamais la vitesse que l'utilisateur a choisie ;
  *Remplace « et sans résolution la tenue suspend (S89) ; une vitesse lunaire posée à la raquette
  suspend aussi » : sans ciel, la tenue continue sur la fiche (S89) [H 2026-10-24].*
- **les planètes** sont tenues comme une position fixe, celle du goto, rafraîchie par un nouveau
  goto ou un recadrage. [I] Leur mouvement propre, de l'ordre de la minute d'arc par heure au plus,
  est faible devant le champ de l'oculaire ; une vitesse d'éphéméride serait une amélioration, pas
  un besoin.

S75 n'est pas rouvert.

**Le décalage de vitesse n'est pas gardé à la réouverture, même quand le bail court encore**
[arbitrage de l'architecte, 2026-10-18]. La règle écrite reste celle d'E11-5 : une session perdue
pendant une tenue la suspend (`mount_mute`, S88), toute suspension annule le décalage de vitesse —
le ciel perdu ne suspend que quand plus rien ne s'anticipe (`blind`, S89) —, et à la réouverture, la
marque présente, la liaison annule toujours, puis la
boucle repose (S80, S88 ; contrat § 6.4, « À l'ouverture » ; `7_Docs/contrat-socket-liaison.md`
§ 4.5, « La marque »). *Remplace « puis le pointage repose » [décision 1, #341 ; contrat de la
conduite § 12, E7].* *Remplace « toute suspension annule le décalage de vitesse, sauf le ciel
perdu » : le ciel perdu est la tenue à l'aveugle, qui n'est pas une suspension [H 2026-10-24].* *Pourquoi* : le motif tient en un ordre de grandeur. Une coupure plus courte
que `‹bail décalage›` fait perdre au plus une seconde environ de décalage, la repose suivant à la
mise à jour d'après : au plus `‹borne›` × 1 s, soit 15″ sur le ciel, invisible à 81×, le critère de
l'humain (étude E11 § 11.1). En face, garder le décalage coûterait une règle de plus à l'ouverture,
et un état — la dernière pose et son bail — gardé à travers la perte de session. La question posée à
l'architecte par #154 est refermée ; S80, S88 et R-suspendre ne changent pas.

## 6. Les résidus que le fil ne peut pas fermer

Ce sont les seuls cas où Cyclops peut laisser la monture pire que sans lui (G4). Le fil n'offre ni
verrou, ni écriture conditionnelle, ni annulation (contrat § 6.2) : aucun n'est fermable depuis le
fil. Pour chacun : ce qu'il est, sa borne, ce que Cyclops en voit après coup, et ce qu'il fait de
l'inconnu.

**R1 — Le résidu d'une trame interrompue** (contrat § 2.6).
- *Ce que c'est* : un début de trame resté dans le tampon de la carte, exécuté au `#` suivant, qui
  est celui de la prochaine ouverture. Il naît d'une coupure du Pi en pleine écriture, ou d'un câble
  débranché en pleine trame. Des octets parasites émis par le Pi quand son alimentation s'établit ou
  tombe font rejeter la trame suivante s'ils ne commencent pas par `:` (`CommandSerial.cpp:49-57`) ;
  [I] des parasites qui formeraient `:` puis une lettre de commande sont possibles mais improbables
  [essai D2].
- *Borne* : la fenêtre est le temps de ligne des trames d'écriture, soit environ 3,1 ms pour chaque
  `:SrL` ou `:SdL`, 2,3 ms pour chaque `:Sz` ou `:Sa`, 1,2 ms pour `:A0,r<n>#`, et 0,7 ms pour `:CM#`,
  `:MA#`, `:A<k>#`, `:AB#` et `:AW#`. Hors séquence et hors séance, Cyclops n'écrit que des lectures,
  dont le résidu est sans effet. Le résidu attend sans limite de temps : rien d'autre que la ligne de
  Cyclops n'alimente ce tampon. Les pires effets, exécutés à la réouverture, peut-être des heures
  plus tard (contrat § 2.6) :
  - un `:CM` **sur la cible du moment**, qui peut être celle qu'un autre client a posée
    entre-temps : la monture est alors synchronisée sur une position fausse, et le suivi démarre s'il
    était arrêté, avec sa grâce (F8) ;
  - un `:A0`, tronqué de `:A0,r<n>#` : une séance classique à deux étoiles, qui efface le modèle,
    EEPROM comprise, remet les cibles à 0/0 et resynchronise sur la maison ;
  - un `:MA` : un goto vers la cible en hauteur-azimut du moment ; refusé avec `5`, il abandonne le
    goto en cours d'un autre client ;
  - un `:A<k>` : une étoile enregistrée contre la cible du moment ; hors séance, un sync ou une séance
    à deux étoiles (contrat § 4.14) ;
  - un `:SrL` ou un `:SdL` tronqué remplace une coordonnée de la cible.
- *Ce que Cyclops détecte après coup* : la réponse au `#` de l'ouverture (F6, S10), et ce qu'en
  montrent `:GXAS#` et `:GXAn#`. Il ne détecte pas les résidus qui ne répondent rien (F6), ni la
  valeur exacte posée.
- *Ce qu'il tient pour inconnu* : la position que croit la monture après un `N/A#` ; la cible après
  un `1`. *Ce qu'il en fait* : un sync correctif après un `N/A#` (§ 4.5), ou « recalage à refaire » si
  P11 manque ; la cible est laissée, et préservée comme T0 à la séquence suivante ; une séance ou un
  goto relus suivent S10. Rien n'est restauré : Cyclops a redémarré, il ne sait plus rien de l'avant.
- *Preuve* : `deg_s10_residu_cm_rejoue`, `deg_s10_residu_ma_rejoue`, `deg_s10_residu_alignement` ;
  [carte 7] ; [essai D1], [essai D2].

**R2 — Les fenêtres de prise et de restauration de la cible** (contrat § 6.2, fenêtre résiduelle).
- *Ce que c'est* : une cible posée par un autre client entre la lecture de T0 (la relecture qui suit
  la marque « sync en vol », § 4.3) et l'exécution de `:SdL P` est écrasée par P, puis « restaurée »
  en T0, plus ancienne. Une cible posée entre la lecture de l'étape 5 et l'exécution de `:SdL T0`
  est écrasée par T0. Si les trames des deux clients s'entrelacent, la cible peut finir mêlée :
  l'AD de l'un, la Dec de l'autre. Le goto de centrage après un recadrage (contrat § 6.3) a les
  mêmes deux fenêtres, autour de C.
- *Un cas étroit, E et la maison* [I : étude E12 § 6.4]. Une troncature juste après le `L` de
  `:SrL`, suivie de `:SdL…`, se lit 0 et mange la Dec : la cible devient (0, Dec de T0), un élément
  de E. Si la Dec de T0 vaut 0, une cible remise à 0/0 par un autre client (S26) serait classée « à
  Cyclops », et écrasée par la restauration de T0. Le dommage est celui de R2 ; le test différentiel
  de E le montrera (`deg_s09_ensemble_e_contre_la_carte`).
- *Borne* : chaque fenêtre dure, sans gel, une lecture `:GXAS#` et deux poses : avec les valeurs de
  départ, au plus `‹délai(:GXAS#)›` + 2 × `‹délai(:SrL)›` + 3 × `‹silence›`, soit 170 ms, et en
  pratique de l'ordre de 50 à 60 ms : 31 ms de ligne et trois `‹silence›`. Un gel de Cyclops entre
  le contrôle de fraîcheur et l'écriture l'allonge de toute sa durée (R7). Le pire effet : l'autre client perd sa dernière
  cible au profit de la précédente ; un goto qu'il lancerait sans reposer sa cible irait vers T0.
- *Ce que Cyclops détecte après coup* : rien sur le fil : la relecture montre T0, et rien ne dit que
  T0 a été remplacé entre-temps. Il voit seulement qu'il s'est figé (R-fraîcheur, R-horloge), donc
  que la fenêtre s'est élargie.
- *Ce qu'il tient pour inconnu* : si une cible d'un autre client a été écrasée. *Ce qu'il en fait* :
  il journalise une fenêtre élargie ; il ne répare rien, faute de savoir quoi.
- *Preuve* : `deg_s20_cible_autre_client_fenetre_prise`,
  `deg_s20_cible_autre_client_fenetre_restauration` : ces tests montrent l'angle mort ; ils
  vérifient que Cyclops ne prétend rien.

**R3 (révisé) — Le Pi s'arrête entre la pose de P et la fin de la restauration** [arbitrage de
l'architecte, 2026-10-18, E12-8].
- *Ce que c'est* : une coupure du Pi, ou son redémarrage, de l'étape 2 à l'étape 7 laisse la cible
  à P, ou à un mélange de P et de T0. T0 est perdu avec `/run`, et la marque « sync en vol » avec
  lui. Un sync peut aussi avoir été fait sans être relu. **La mort de la liaison seule n'est plus ce
  résidu** : `/run` survit à sa relance par le superviseur, et la marque « sync en vol » lui fait
  reprendre la séquence à son ouverture, T0 restauré si la cible est encore à Cyclops (§ 4.4 ; S33).
- *Borne* : la fenêtre va de l'écriture de `:SrL P` à la relecture de l'étape 7, de l'ordre de
  0,17 s par sync avec les valeurs de départ [I : étude E12 § 5.3]. Le pire effet : l'autre client
  trouve comme cible la position où pointe la monture ; un goto qu'il lancerait sans reposer sa
  cible n'irait nulle part, et une erreur de pointage mesurée contre la cible serait nulle.
- *Ce que Cyclops détecte après coup* : rien, sauf la trace d'un résidu (R1) au `#` de l'ouverture.
- *Ce qu'il tient pour inconnu* : la cible et le sync de la séquence perdue. *Ce qu'il en fait* :
  rien de particulier ; la cible trouvée est la T0 de la séquence suivante.
- **Ce qui le fermerait** : la même marque sur la partition inscriptible du Pi, quand elle existera,
  comme la marque durable de R12 : une écriture en mémoire flash par sync, avec ses propres cas de
  corruption à une coupure, et une réparation fondée sur un savoir d'avant une absence de durée
  inconnue. L'argument qui écartait tout journal (« une écriture disque par sync ») a été écrit quand
  Cyclops était un démon ; `/run` est en mémoire, et la marque de K4 y vit déjà (contrat § 6.4). La
  marque de séance (§ 4.7) n'est ni ce journal ni la marque « sync en vol » : une écriture par
  séance, qui ne sert qu'à savoir qu'une séance peut être restée ouverte.
- *Preuve* : `deg_s33_redemarrage_cyclops_a_chaque_etape` (la liaison arrêtée avant chaque échange,
  puis relancée sans `/run`) ; [essai D8].

**R4 — Un état en attente, invisible, consommé par le sync.** Deux cas.
- *(a) Séance `:AA#`.* Après `:AA#`, les deux syncs suivants, de n'importe quel client, deviennent des
  étoiles d'alignement (`Command_C.cpp:26-44`). Le premier pose une référence : l'octet 99 passe de
  0 à 1 (`libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:111`). Le second ferme la séance et
  recalcule le modèle ; l'octet 99 revient à 0
  (`libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:114-118, 245-265`) [test
  `point_08_an_open_aa_session_absorbs_the_next_two_syncs`].
  - *Borne* : **un seul sync de Cyclops par séance**. Après lui, l'octet 99 vaut 1, et P8 bloque tout
    sync jusqu'à la fin de la séance. Le pire effet : la position du tube vue par Cyclops devient la
    première étoile de la séance de l'autre client, et son sync suivant ferme le modèle avec elle. Si
    la cible avait été remise à 0/0 dans la fenêtre de R6, cette étoile est fausse. Une séquence
    initiale peut tomber dans la séance alors que `:AA#` a arrêté le suivi (S19).
  - *Détecté après coup* : sûrement, par l'octet 99 à l'étape 5 (verdict 5a).
  - *Inconnu, et ce qu'il en fait* : rien n'est inconnu de l'état ; ce qui reste inconnu, c'est
    l'intention de l'autre client. Cyclops passe en Lecture seule jusqu'au retour de l'octet 99 à 0,
    journalise, et n'envoie jamais `:AB#`, qui remettrait le modèle à zéro.
- *(b) Demande de côté de pilier.* Une demande `:SmE#` ou `:SmW#` non utilisée est consommée par le
  prochain sync, celui de Cyclops compris, qui se fait alors de ce côté (`Command_C.cpp:14-19`) [test
  `point_08_a_side_request_is_invisible_then_consumed_by_cyclops_sync`]. En alt-az, `:SmW#` demande le
  côté « au-delà du pôle » (`Command_S.cpp:205`) [I : la monture se croit alors l'axe 2 retourné].
  - *Borne* : un sync. Le pire effet : la monture se croit dans l'autre configuration d'axes ; ses
    gotos et son suivi suivants partent de cette croyance.
  - *Détecté après coup* : l'octet 0 bit 7 change à l'étape 5 (verdict 5b). Une demande du côté
    courant ne change rien, et ne se voit pas.
  - *Inconnu, et ce qu'il en fait* : si la monture se croit retournée à tort. Cyclops passe en Lecture
    seule et journalise. Il ne fait pas de sync correctif : il se ferait du côté courant, le mauvais.
- *Preuve* : `deg_s19_seance_aa_absorbe_un_sync`, `deg_s28_cote_de_pilier_consomme` ; [essai D3],
  [essai D4].

**R5 — Les réglages invisibles changent pendant la séquence.**
- *Ce que c'est* : la réfraction du firmware (H5), le mode de recalage par codeurs (H6), ou le lieu
  changent entre l'étape 0 et l'exécution de `:CM#` (F3). Le sync est alors fait sous une hypothèse
  fausse. Un aller et retour du réglage dans la fenêtre est invisible.
- *Borne* : la fenêtre va de l'étape 0 à l'étape 4, au plus `‹durée max séquence›`. Pire effet,
  réfraction : le sync passe par la réfraction du firmware à la hauteur de P (`MountGotoSync.cpp:115-122`),
  et la monture se croit décalée de cette réfraction [I : de l'ordre de la minute d'arc à 45° de
  hauteur, d'une demi-douzaine vers 10°]. Pire effet, recalage : les axes sont ensuite recalés sur les
  codeurs (`MountGotoSync.cpp:159-229`), et le sync ne tient qu'à leur résolution près (contrat H6).
- *Détecté après coup* : l'étape 8 voit le réglage changé, sans dire s'il l'a été avant ou après
  `:CM#`.
- *Inconnu, et ce qu'il en fait* : le sync est déclassé en douteux. Si l'hypothèse est fausse,
  Cyclops passe en Lecture seule. Quand elle redevient vraie, le premier sync se fait sur une
  nouvelle résolution, et il remplace le douteux : un sync correctif, si P11 tient ; sinon
  « recalage à refaire ».
- *Preuve* : `deg_s15_refraction_pendant_sequence`, `deg_s16_mode_recalage_change`.

**R6 — Un autre client agit entre la lecture de l'étape 3 et l'exécution de `:CM#`.**
- *Ce que c'est* : ce qu'un autre client fait dans cette fenêtre échappe aux préconditions.
  - une cible posée devient la position du sync (5c ; contrat § 6.2, fenêtre résiduelle) ;
  - un sync de sa part est écrasé par celui de Cyclops ;
  - un arrêt du suivi, par lui ou par la sécurité, est défait : `:CM#` relance le suivi et ouvre la
    grâce de 10 s (F8) ;
  - une demande de côté est consommée (R4) ;
  - une remise à la maison (`:AA#`, `:AC#`, `:A0#`, `:W…#`, `:gs#`, `:hF#`) met la cible à 0/0
    (`MountParkHomeController.cpp:286-289` ; `Command_A.cpp:164-165, 337-338`), et `:CM#` synchronise la monture sur AD 0, Dec 0 ;
    après `:AA#`, ce sync devient une étoile d'alignement ;
  - un goto ou un guidage qui démarre fait refuser `:CM#` : c'est sans dommage.
- *Borne* : la fenêtre dure un échange `:GXAS#` : la réponse de 137 octets (23,8 ms de ligne),
  `‹silence›`, puis la trame `:CM#` (0,7 ms). Le pire effet est la remise à la maison suivie du sync
  sur 0/0 : la monture se croit pointée vers un point du ciel sans rapport, peut-être sous
  l'horizon, et la sécurité arrête son suivi (S36) au bout de la grâce, puisque la remise à la
  maison avait arrêté le suivi et que `:CM#` le redémarre. Un suivi arrêté par la sécurité et relancé
  tourne au plus les 10 s de la grâce de plus. Dans les deux cas, une limite d'axe lève quand même
  son erreur tout de suite (F8).
- *Détecté après coup* : la cible à 0/0 se voit à l'étape 5 (verdict 5c), et l'absorption par
  `:AA#` aussi (5a). Un sync écrasé, un suivi relancé et une demande de côté du côté courant ne se
  voient pas.
- *Inconnu, et ce qu'il en fait* : ce qui ne se voit pas reste inconnu, et Cyclops n'y fait rien.
  Après un sync sur 0/0, il demande un sync correctif si les préconditions le permettent, P11
  comprise : `:CM#` ayant redémarré le suivi, elle tient d'ordinaire ; sinon, « recalage à refaire ».
  Si P8 bloque, il reste en Lecture seule. Dans une séance par étoiles (`:A0#`), la première étoile
  resynchronise la monture et efface l'erreur (`Command_A.cpp:259-264`). Dans une séance `:AA#`,
  rien ne l'efface : la première étoile est fausse, et le modèle que fermera le sync suivant de
  l'autre client le sera aussi (R4).
- *Preuve* : `deg_r6_sync_autre_dans_la_fenetre`, `deg_r6_maison_dans_la_fenetre`,
  `deg_r6_suivi_arrete_dans_la_fenetre`.

**R7 — Une écriture retardée par un gel de Cyclops.**
- *Ce que c'est* : Cyclops se fige après son dernier contrôle et avant que ses octets partent : un
  processus suspendu, un noyau qui cale. L'écriture s'exécute sur un état qu'il n'a pas vu. Pour
  `:CM#`, c'est un sync sur une position dont la résolution a vieilli, et sur des préconditions
  périmées. Pour une pose de cible, c'est R2 élargi. Pour une trame d'OPM, c'est R11 élargi.
- *Borne* : la durée du gel, que Cyclops ne borne pas. `:CM#` reste refusé si la monture bouge à son
  exécution. Le pire effet : un sync sur P alors qu'un autre client a déplacé la monture pendant le
  gel, sans mouvement en cours au moment de l'exécution.
- *Détecté après coup* : R-fraîcheur au retour de l'appel d'écriture, et R-horloge entre les étapes 3
  et 5 : un gel au-delà de `‹fraîcheur›` se voit toujours après coup.
- *Inconnu, et ce qu'il en fait* : si la monture a bougé pendant le gel. Le sync est douteux
  (verdict 5g) ; un sync correctif le remplace, si P11 tient ; sinon « recalage à refaire ».
- *Preuve* : `deg_s35_gel_avant_cm`.

**R8 — Une altération que la validation ne voit pas.**
- *Ce que c'est* : un paquet `:GXAS#` touché en deux octets dont les erreurs se compensent dans la
  somme de contrôle, et qui décode en valeurs vraisemblables (contrat § 5.2) ; ou une trame de
  Cyclops touchée en plus d'un octet, dont la valeur lue sort de E.
- *Borne* : il faut au moins deux erreurs dans le même paquet ou la même trame. [I] La probabilité
  par échange est de l'ordre du carré du taux d'erreur par octet ; l'essai 1 du contrat mesure ce
  taux. Le pire effet : une décision prise sur une lecture fausse, par exemple une cible d'un autre
  client restaurée en T0, ou une cible de Cyclops prise pour celle d'un autre et laissée.
- *Détecté après coup* : non.
- *Inconnu, et ce qu'il en fait* : rien de plus que la validation du contrat et le classement par E ;
  le taux de réponses invalides est journalisé, et un taux qui monte annonce le risque (S13).
- *Preuve* : `deg_r8_gxas_deux_octets_compenses` (le test montre la limite) ; [carte 1].

**R9 — Une construction de modèle qui échoue laisse la monture sans modèle.** Résidu voulu et assumé,
par arbitrage de l'humain.
- *Ce que c'est* : `:A0,r<n>#` efface le modèle enregistré, en RAM et en EEPROM, à l'ouverture de la
  séance (contrat §§ 4.13, 6.6) [test `a0_and_ab_erase_the_saved_model`]. Une séance qui ne va pas
  jusqu'à `:AW#` (interrompue, abandonnée par l'utilisateur, refusée à l'acceptation, perdue avec un
  redémarrage de la carte, ou close sans `:AW#` parce que Cyclops s'est arrêté) laisse la monture sans
  modèle : tout de suite, ou au prochain démarrage de la carte pour un modèle clos qui n'est qu'en RAM.
  Le fil n'offre aucun moyen de construire un modèle sans effacer celui qui est enregistré (`:A0`,
  `:A*` et `:AA#` effacent tous, contrat § 8), ni de relire ou de remettre l'enregistrement (contrat
  § 4.16).
- *Borne* : une séance. [I] Le pire effet ne vient que de la première mise en service : la
  construction ne s'ouvre que sans modèle valide (§ 4.6, point 3), et tous les chemins qui rendent
  le modèle non valide ont déjà effacé l'enregistrement (contrat § 4.16) ; la séance provisoire
  s'ouvre, elle, même sur une monture qui a un modèle enregistré (contrat § 6.7), et c'est son prix.
- *Ce que Cyclops détecte après coup* : la relecture de l'abandon (octet 1 bit 3 = 0, `:GXAn#` =
  `0#`) ; après un redémarrage de la carte, l'octet 1 bit 3 à l'ouverture.
- *Inconnu, et ce qu'il en fait* : rien de l'état n'est inconnu, sauf un `:AW#` sans réponse, que seul
  le prochain démarrage de la carte tranche (§ 4.7). Cyclops signale « monture sans modèle » ; le
  prochain OPM prend le chemin de la construction.
- *Preuve* : `deg_r9_construction_interrompue_sans_modele`, `deg_r9_modele_clos_non_enregistre` ;
  [test `a0_and_ab_erase_the_saved_model`].

**R10 — La cible en hauteur-azimut d'un autre client est remplacée par la montée.**
- *Ce que c'est* : la cible en hauteur-azimut est unique et partagée (contrat § 4.11). Les `:Sz` et
  `:Sa` de Cyclops la remplacent, et rien ne la relit : Cyclops ne peut ni la prendre avant, ni la
  remettre après. Un autre client qui a posé la sienne et ne l'a pas encore employée (`:MA#`, `:CA#`,
  le push-to) emploie celle de Cyclops.
- *Borne* : la fenêtre est celle de l'autre client, entre sa pose et son emploi ; Cyclops ne la
  connaît pas. Le pire effet : son goto `:MA#` va au point de la montée de Cyclops, son `:CA#`
  synchronise la monture sur ce point.
- *Détecté après coup* : non. Les gotos et les syncs de l'autre client se voient (S21, S22), pas leur
  cible.
- *Inconnu, et ce qu'il en fait* : rien. Cyclops ne pose la cible en hauteur-azimut que pour un
  mouvement qu'il lance aussitôt (§ 4.6), ce qui la rend aussi courte que possible.
- *Preuve* : `deg_r10_cible_hauteur_azimut_remplacee` (le test montre la limite).

**R11 — Un autre client agit entre la dernière lecture de Cyclops et une commande d'OPM.** C'est la
fenêtre de R6, devant les commandes d'OPM que la carte accepte sans garde, ou dont le refus a un
effet : `:MA#`, `:A0,r<n>#` et `:A<k>#`.
- *Ce que c'est* :
  - un goto lancé : le `:MA#` de Cyclops est refusé avec `5`, ce qui abandonne le goto de l'autre et
    laisse une demande d'arrêt qui arrête son goto suivant dès son départ (contrat § 4.8) [test
    `a_goto_after_a_goto_refused_with_5_stops_at_once`] ; `:A0,r<n>#` est accepté pendant le goto,
    sans sa synchronisation sur la maison (contrat § 4.13) [test
    `a0_during_a_goto_opens_a_session_without_its_sync_at_home`] ; `:A<k>#` enregistre une étoile
    sur des axes en mouvement ;
  - une cible posée : `:A<k>#` enregistre la cible de l'autre comme étoile (contrat § 4.14) ;
  - une cible en hauteur-azimut posée entre la pose de Cyclops et son `:MA#` : la montée va au point
    de l'autre ;
  - un guidage : `:MA#` est refusé avec `7`, sans dommage ; `:A<k>#` enregistre une étoile en
    mouvement.
- *Borne* : un échange `:GXAS#` et la trame, comme R6, grâce à la lecture fraîche qui précède chaque
  commande (§§ 4.6, 4.7) ; un gel de Cyclops l'allonge (R7). Le pire effet : le goto d'un autre client
  abandonné, et son goto suivant arrêté.
- *Détecté après coup* : le refus `5` ou `7` de `:MA#` ; un goto ou un guidage relus après `:A0,r<n>#`
  ou `:A<k>#`, qui interrompent la séance ; une montée qui n'arrive pas (S40). Une étoile prise sur la
  cible de l'autre ne se voit qu'au RMS, si elle est loin.
- *Inconnu, et ce qu'il en fait* : Cyclops ne relance pas le goto de l'autre client, qu'il ne connaît
  pas. Il abandonne la montée (S39, S41), ou interrompt la séance (S46).
- *Preuve* : `deg_r11_goto_autre_avant_ma`, `deg_r11_goto_autre_avant_etoile`,
  `deg_r11_cible_autre_avant_etoile`.

**R12 — Le décalage de vitesse d'un autre client pris pour celui de Cyclops, par sa signature.**
- *Ce que c'est* : à la première ouverture d'un lancement de la liaison sans la marque « en vol »
  (après un redémarrage du Pi, qui perd `/run` ; ou de la liaison seule), un δ relu dont l'octet 0
  vaut 0xff est tenu pour celui de Cyclops, et annulé (contrat §§ 4.10, 6.4 ; S86) [arbitrage de
  l'architecte, 2026-10-17, E11-3]. Un autre client dont le δ non nul a, par hasard, son octet 0 à
  0xff le perd, avec son ρ. Quand cette annulation échoue, elle reste due (contrat § 6.4) : la
  fenêtre s'étend de l'ouverture à son issue, et tout décalage non nul relu pendant ce temps est
  annulé, celui d'un autre client compris [décision de l'architecte, #395].
- *Borne* : **une chance sur 256** pour un δ quelconque d'un autre client, et seulement s'il en a
  posé un ; un δ nul n'a pas la signature. Pendant une annulation due, la chance n'y est plus : la
  durée de l'obligation, de l'ouverture à zéro relu ou à une pose de Cyclops. Le pire effet : la vitesse de suivi que l'autre client
  avait posée remplacée par le sidéral.
- *Ce que Cyclops détecte après coup* : rien de plus que ce qu'il dit : l'annulation est publiée,
  avec sa cause, la signature.
- *Ce qu'il tient pour inconnu* : si le décalage était le sien. *Ce qu'il en fait* : il le dit.
  **La marque durable** — sur la partition inscriptible du Pi, quand elle existera — fermera ce
  résidu ; la signature reste jusque-là. Elle fermera aussi le trou que l'annulation due laisse :
  un redémarrage du Pi après un `:SXRd` coupé perd `/run`, et la marque avec lui ; la signature la
  remplace à la première ouverture si δ la porte encore, mais la valeur indéterminée d'un `:SXRd`
  coupé peut l'avoir perdue.
- *Preuve* : `deg_s86_pi_redemarre_decalage_signe_annule` (le test montre la limite).

**R13 — La dérive d'un décalage de vitesse orphelin.**
- *Ce que c'est* : un décalage de vitesse que personne n'annule tout de suite continue de
  s'appliquer : la monture suit à une vitesse autre que sidérale. Sans Cyclops, elle suivrait au
  sidéral. Les cas : la boucle figée, jusqu'à l'expiration du bail (S83, S84) ; la liaison figée ou
  morte, jusqu'à ce que le superviseur la relance et qu'elle rouvre (S85) ; la session perdue (S88) ;
  le Pi redémarré ou éteint, jusqu'à la première ouverture qui le reconnaît par sa signature (S86).
  *Remplace « le pointage figé » : la boucle pose le décalage de vitesse [décision 1, #341 ; contrat
  de la conduite § 12, E7].*
- *Borne* : la vitesse, par `‹borne›` (contrat § 4.9) : avec |ρ| ≤ 1, la vitesse en angle horaire
  reste entre 0 et 2 fois le sidéral — au pire « suivi arrêté » ou « suivi double » — et |δ| ≤ 15″
  par seconde sidérale. La durée : `‹bail décalage›` pour S83 ; le délai du superviseur et
  l'ouverture pour S85 ; l'absence du Pi pour S86, sans borne s'il ne revient pas, la monture restant
  alors comme un suivi arrêté ou double, dans ses limites de sécurité.
- *Ce que Cyclops détecte après coup* : l'annulation qu'il fait, publiée ; le décalage relu à
  l'ouverture.
- *Ce qu'il tient pour inconnu* : la position que la dérive a donnée au tube. *Ce qu'il en fait* :
  la tenue repart, par le grand écart si l'écart est grand et que la dérive l'explique, par
  l'écart inexpliqué sinon, relocalisée sans mouvement (S90 ; § 5.11).
  *Remplace « par le grand écart si l'écart est grand (§ 5.11) » seul (§ 5.11, « Le grand écart »,
  la règle).*
- *Preuve* : `deg_s83_bail_expire_annule`, `deg_s85_liaison_relancee_annule_le_decalage_marque`,
  `deg_s86_pi_redemarre_decalage_signe_annule`.

**R14 — Le décalage de vitesse d'un autre client pris pour celui de Cyclops, par la marque.**
[relevé par le juge de #154 ; nommé par l'architecte, 2026-10-18]
- *Ce que c'est* : avec la marque « en vol », tout décalage de vitesse relu à l'ouverture est tenu
  pour celui de Cyclops, et annulé (contrat § 6.4, « À l'ouverture » ; S80, S81, S85, S88). C'est
  voulu : un résidu `:SXRr` ou `:SXRd` sans sa virgule (S81) donne une valeur indéterminée, que rien
  ne distingue d'une valeur posée par un autre client. Mais un client USB peut poser son propre
  décalage pendant la fenêtre où la marque est là sans que la liaison relise : la liaison morte
  (S85), ou la session perdue, la carte vivante (S88). Ce décalage-là est annulé à la réouverture,
  avec son ρ et son δ. Et quand l'annulation de la réouverture échoue, elle reste due (contrat
  § 6.4) : un décalage qu'un autre client pose pendant qu'elle court est annulé à la tentative
  suivante [décision de l'architecte, #395].
- *Borne* : la fenêtre, de la perte de la session (ou de la mort de la liaison) à la réouverture :
  `‹N échecs›` échanges et une ouverture au moins, plus le délai du superviseur pour S85 ; prolongée,
  quand l'annulation de la réouverture échoue, jusqu'à son issue — zéro relu ou une pose de Cyclops ; et
  seulement si un autre client pose un décalage de vitesse pendant cette fenêtre, la marque étant
  là — une tenue en cours. Le pire effet : la vitesse de suivi que l'autre client avait posée
  remplacée par le sidéral.
- *Ce que Cyclops détecte après coup* : rien de plus que ce qu'il dit : l'annulation est publiée
  (`rate_offset_cancelled`), avec sa cause, la marque, et la lecture sur laquelle elle a été décidée
  (`before`), qui montre la valeur annulée.
- *Ce qu'il tient pour inconnu* : si le décalage relu était le sien. *Ce qu'il en fait* : il le dit,
  et n'en fait pas plus : la règle de l'ouverture ne change pas [arbitrage de l'architecte,
  2026-10-18].
- *Preuve* : `deg_r14_decalage_pose_pendant_la_coupure_annule` (le test montre la limite).

**R15 — Une trame de Cyclops changée d'un octet en une autre commande de la carte.** [étude E12,
§ 6.3 ; arbitrage de l'architecte, 2026-10-18, E12-10 ; la liste est celle du crible de la fausse
monture, #189]
- *Ce que c'est* : la carte aiguille sur les premières lettres d'une trame (contrat § 2.1) : une
  lettre de commande changée en route fait d'une trame de Cyclops une autre commande, qui sort de E
  (E ne contient que des cibles, § 4.3). Le crible de la fausse monture change chaque octet de la
  partie commande des onze lectures du jeu fermé que la liaison envoie et des trames d'écriture du
  décalage de vitesse, du sync et du goto de centrage (les lectures du contrat § 3.1 et les trames de
  son § 3.4 y entreront avec l'opération qui les envoie), en chacune des 252 autres valeurs, sur une carte dans un état connu,
  et relève ce que la carte en fait (`4_Firmware/fake-mount/README.md`, « What a frame of Cyclops
  changed by one byte becomes ») [test
  `r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`]. Ce qui ne retombe
  pas dans E :
  - **`:SrL`, `:SdL`**, changées à leur lettre de coordonnée : en `:SM`, `:SN`, `:SO`, `:Sn`, le nom
    d'un site écrit à l'EEPROM ; en `:SU`, la position courante enregistrée comme position
    utilisateur, à l'EEPROM ; toutes répondent `1`, comme une pose réussie (contrat § 4.5) [test
    `one_byte_turns_srl_into_su_which_stores_the_user_position_and_answers_1`] [test
    `one_byte_turns_srl_into_sn_which_writes_the_site_name`]. **`:SdL` changée à son `S`** est
    `:Td…#`, qui **arrête le suivi**, et répond `1` (contrat § 4.6) ;
  - **`:CM#`** : en `:CU#`, la cible remplacée par la position utilisateur et la monture
    synchronisée dessus, réponse `N/A#` [test
    `one_byte_turns_cm_into_cu_which_poses_the_target_and_syncs`] ; en `:CA#`, un sync sur la cible
    en hauteur-azimut, réponse `N/A#` ; en `:RM#`, la vitesse de rappel des déplacements changée ;
    en `:CS#`, le même sync que `:CM#`, sans réponse, sans dommage (contrat § 4.7) ;
  - **`:MS#`** : en `:Me#`, `:Mw#`, `:Mn#`, `:Ms#`, un axe lancé sans fin, sans réponse [test
    `one_byte_turns_ms_into_mn_a_move_without_end`] ; en `:MU#`, un goto vers la position
    utilisateur, qui remplace la cible ; en `:MA#`, un goto vers la cible en hauteur-azimut ; en
    `:CS#`, un sync sur la cible au lieu d'un goto vers elle ; en `:TS#`, le suivi solaire ; en
    `:M@#`, une spirale armée qui ne bouge pas, réponse `1` (contrat § 4.8) ;
  - **les lectures** : une lecture `:GX…#` changée à sa première lettre en `$` est `:$X…#`, qui
    réinitialise les codeurs et les moteurs (`Command_dollar.cpp:22-26`) : la position rapportée
    saute ; toute lecture changée à sa deuxième lettre en `O` est `:GO…#`, qui écrit à l'EEPROM le
    nom du site 2 s'il n'en a pas (`Command_G.cpp:167-182` ; contrat § 8) ;
  - **`:SXRr`, `:SXRd`** (contrat §§ 4.9, 4.10) : en `:$X`, comme une lecture ; en `:SU`, la position
    utilisateur ; à leur lettre d'axe, en `:SXR0`, `:SXRA`, `:SXRD`, `:SXRX`, une écriture des
    vitesses enregistrées à l'EEPROM, ou en `:SXRd`, `:SXRr`, `:SXRh`, un autre décalage posé.
- *Borne* : une erreur d'un octet sur une des lettres de commande d'une trame. [I] La probabilité par
  échange est de l'ordre du taux d'erreur par octet (l'essai 1 du contrat, [carte 1]) multiplié par
  la part des valeurs nuisibles, n sur 252 pour une position, n lu dans la table du crible : 5 pour
  la lettre `r` de `:SrL` ; 3 pour `:CM#` en tout (`:CU#`, `:CA#`, `:RM#`) ; 9 pour `:MS#` ; 1 ou 2
  pour une lecture. Les lectures passent toutes les 250 ms, les écritures du sync quelques fois par
  minute au plus. Les pires effets :
  - la position utilisateur d'un autre client remplacée, son prochain `:MU#` ou `:CU#` faux ; le nom
    d'un site écrasé ; les vitesses enregistrées réécrites ;
  - la cible d'un autre client effacée sans restauration (`:CU#`) ;
  - la monture synchronisée sur un autre point (`:CA#`, et `:CS#` à la place d'un goto) ;
  - le suivi arrêté (`:Td…#`), ou passé au solaire (`:TS#`), par une trame de Cyclops ;
  - un axe qui court sans fin, jusqu'à la garde ci-dessous ;
  - les moteurs réinitialisés (`:$X…#`) : la position que croit la monture perdue.
- *Ce que Cyclops détecte après coup* :
  - **rien** pour l'EEPROM : ni le nom d'un site, ni la position utilisateur, ni les vitesses
    enregistrées ne sont dans `:GXAS#`, et la réponse est celle que Cyclops attendait ;
  - `:CU#` : une cible « à un autre client », la position égale à elle, qu'il prend pour une cible
    posée dans la fenêtre de `:CM#` : 5c ;
  - `:CA#` : 5i, qu'il prend pour un sync accepté puis défait, ou une réponse perdue ;
  - `:Td…#` : le suivi relu arrêté à l'étape 3 (P10) ; `:TS#` : le mode et l'octet 68 changés, le
    décalage de vitesse relu d'« un autre client » (contrat § 6.4) ; `:RM#` : l'octet 1 bits 0-2 ;
  - `:Me#` et les autres : `:MS#` sans réponse, puis le guidage « boutons » (3) relu ;
  - `:MU#`, `:MA#` : un goto relu, vers une autre cible ; `:CS#` : ni réponse ni goto, la position
    relue à la cible ; `:M@#` : la réponse `1`, que la table du contrat § 4.8 lit « sous la hauteur
    minimale », et la spirale relue (octet 1 bit 7) ;
  - `:$X…#` : la position rapportée qui saute, sans goto ;
  - un autre décalage de vitesse : la relecture de la pose (S71).
- *Ce qu'il tient pour inconnu, et ce qu'il en fait* :
  - l'EEPROM : rien ; il ne peut ni la lire ni la remettre ;
  - le 5c de `:CU#` suit le § 4.3 : aucune restauration, T0 perdu ; un correctif suit (§ 4.5) ;
  - le 5i de `:CA#` suit le § 4.3 : la cible est restaurée, la monture reste mal synchronisée jusqu'au
    prochain sync. **5i n'est pas un déclencheur de correctif** [arbitrage de l'architecte,
    2026-10-18, E12-10] : ce résidu reste dit, borné par sa probabilité ;
  - `:Td…#` : le chemin d'abandon, la cible restaurée ; le suivi reste arrêté, et le pointage le lit
    comme S23 : P11 refuse un correctif ;
  - `:TS#` : un décalage d'« un autre client », que la liaison n'annule pas (contrat § 6.4) ; la tenue
    le traite comme S75 et S76 ;
  - **le déplacement sans fin est arrêté aussitôt** [arbitrage de l'architecte, 2026-10-18, E12-10] :
    un `:MS#` sans réponse ou à réponse invalide, suivi d'un `:GXAS#` qui montre le guidage
    « boutons » que ni le relais ni la voie ne tiennent, est arrêté par la ligne d'arrêt de la
    liaison (contrat § 13.1, `move stop` ; `7_Docs/contrat-socket-liaison.md` § 10.6), et dit
    (`move_stop`, cause `orphan_after_goto`). Sans cette garde, l'axe courrait jusqu'à la prochaine
    ouverture (la [proposition 11]) ;
  - un goto vers une autre cible, une spirale armée, un sync à la place d'un goto : la liaison rend ce
    qu'elle a relu, et n'envoie jamais `:Q#` ; le pointage le voit à l'arrivée, ou à la résolution
    suivante (S65 à S67) ;
  - `:$X…#` : P10 refuse tout sync sur une pose d'avant le saut. Ce n'est pas un déclencheur du
    § 4.5 ; ce que le pointage fait d'une monture qui se croit ailleurs est à P3h.
- *Ce que le crible ne montre pas* (son README) : une variante dont aucune lecture de sa liste ne
  voit l'effet, un état en RAM hors de `:GXAS#` et du jeu fermé (comme un côté demandé par `:Sm`) ;
  un effet qui dépendrait de l'instant ; les trames d'OPM, qui n'y sont pas encore (point 5).
- *Preuve* : les faits du firmware, par les tests de la fausse monture cités ci-dessus ; ce que la
  liaison en fait : `deg_r15_srl_change_en_su_ecrit_la_position_utilisateur` (le test montre la
  limite), `deg_r15_cm_change_en_cu_remplace_la_cible`, `deg_r15_ms_change_en_mn_arrete_aussitot`.

## 7. Ce que la fausse monture doit savoir simuler

Ce paragraphe a été écrit quand la fausse monture était à écrire. Elle fait maintenant tourner le
firmware du commit cité, compilé sur l'hôte (`4_Firmware/fake-mount/`) : chaque point qui suit y a
son test, `point_NN_…` de `tests/checklist.rs`, et son `README.md` dit, point par point, comment il
est tenu et ce que le harnais produit à la place du firmware. Les points gardent leur numéro.

Pour que les tests du § 5 existent, la fausse monture doit reproduire, en plus du contrat § 11 :

1. **Le tampon de trame et son ordre** : un tampon par canal, la lecture du canal suspendue tant
   qu'une trame est prête, une trame par tour de boucle (`CommandSerial.cpp:29-71` ;
   `Command.cpp:54-70`) ; un début de trame qui attend le `#` suivant, même après une longue pause, et
   qui s'exécute avec lui (contrat § 2.6).
2. **La réponse au `#` seul** : l'exécution du résidu et sa réponse sur le canal d'origine (F6).
3. **Le blocage de boucle** : des réponses retardées de 20 à 500 ms à la demande, et des réponses qui
   arrivent après le délai du client (`Command_Focuser.cpp:86-121` ; `Command_GX.cpp:201-207`).
4. **L'altération sur la ligne**, dans les deux sens : un octet perdu, changé, ou ajouté, à une
   position choisie par le test.
5. **Le redémarrage** : la ligne muette pendant une durée réglable, d'au moins 3,46 s, et 4,46 s pour
   un redémarrage commandé (F4), puis l'état de redémarrage complet (F4), avec un modèle rechargé
   valide ou non.
6. **Une version annoncée** quelconque, et un nom quelconque (`Command_G.cpp:250-256`).
7. **Un « autre client » piloté par le test, qui agit entre deux trames de Cyclops**, à une fenêtre
   choisie (avant ou après une trame précise), avec au moins : pose de cible (`:Sr`, `:Sd`, `:SrL`,
   `:SdL`, `:CU#`, `:MU#`) ; sync (`:CM#`, `:CS#`, `:CA#`, `:CU#`) ; goto et arrêt (`:MS#`, `:Q#`) ;
   arrêt du suivi (`:Td#`) ; changement de vitesse (`:TL#`, `:ST…#`) ; guidage et spirale (`:Mg`,
   `:M@`) ; parc et maison (`:hP#`, `:hF#`) ; séance `:AA#`, séance par étoiles (`:A0#`, `:A1#`),
   abandon (`:AB#`), remise à zéro (`:AC#`) ; demande de côté (`:SmW#`) ; changement de site (`:W1#`,
   avec et sans mouvement en cours) ; mise à l'heure (`:SXT2…#`) ; réfraction (`:SXrg,y#`) ; mode de
   recalage (`:SXEO…#`) et push-to (`:EMS#`) ; redémarrage (`:$!#`). Pour OPM s'y ajoutent la cible
   en hauteur-azimut et son goto (`:Sz`, `:Sa`, `:MA#`), une étoile étrangère (`:A<k>#`) et
   l'enregistrement (`:AW#`) : le port USB les porte comme les autres.
8. **Les effets de ces actions sur l'état partagé**, tels que le contrat § 7 et ce document les
   décrivent, en particulier :
   - la remise à la maison : cible 0/0, suivi arrêté, « à la maison », position sur la maison,
     refusée si la monture bouge (`MountParkHomeController.cpp:281-306`) ;
   - la séance `:AA#` : la première étoile qui synchronise et pose une référence, la seconde qui
     remet l'octet 99 à 0 et rend le modèle valide (`Command_C.cpp:26-44` ;
     `libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp:97-124, 245-265`) ;
   - la séance par étoiles : phase et numéro d'étoile dans l'octet 100 (`Command_A.cpp:164-175,
     259-312` ; `Command_GX.cpp:236-248`) ;
   - la demande de côté consommée par le sync (`Command_C.cpp:14-19`) ;
   - la spirale : son drapeau, et un premier tour sans état de guidage
     (`MountQueriesTracking.cpp:477-550`) ;
   - « à la maison » effacé dès que le suivi tourne (`MountQueriesTracking.cpp:274-275`).
9. **Le sync qui démarre un suivi arrêté, la grâce de 10 s que ce démarrage seul ouvre, et la
   sécurité** : limites d'axe et de hauteur réglables ; l'erreur d'axe levée tout de suite, même
   pendant la grâce ; l'erreur de hauteur et l'arrêt du suivi après la grâce ; sans grâce, l'arrêt en
   environ 0,25 s (F8).
10. **L'horloge de la carte** : un temps sidéral qui avance au centième de seconde sidérale, une AD
    rapportée qui en dépend, et un saut d'heure à la demande (`TelTimer.hpp:125-131` ;
    `Command_GX.cpp:172-173`).
11. **Les drapeaux invisibles** : réfraction, mode de recalage, hauteurs limites, lisibles
    seulement par les commandes du contrat § 3, et absents de `:GXAS#` (F3).
12. **Un GNSS, sans fix puis avec un fix** (§ 11, point 1 ; S63) : un récepteur absent, présent
    sans fix, ou avec un fix dont l'heure diffère de l'horloge de la carte, posé par le test, la
    carte allumée ou non. Le reste est le firmware : la carte cherche le récepteur une fois, à la
    fin de son démarrage (`Application.cpp:125-130`), et ne voit pas celui qui arrive après ; elle
    ne le lit qu'à la maison ou parquée (`Command_GNSS.cpp:33`) ; elle se met à son heure une seule
    fois après son démarrage, la première fois qu'elle a un fix à la maison (`Command_GNSS.cpp:40-55`) ;
    hors de la maison, les bits 1 à 4 de l'octet 3 tombent 2 s après le dernier fix lu, le bit 0
    reste (contrat H7).
13. **L'horloge de la carte à travers une coupure** (§ 11, point 2 ; S57, S63) : à la mise sous
    tension qui suit une coupure, l'horloge temps réel a continué de tourner, ou elle repart d'une
    heure choisie par le test ; les redémarrages du firmware ne la touchent pas. Ce que fait la vraie
    carte reste [carte 16]. **L'hypothèse par défaut de la fausse monture est l'horloge gardée** :
    c'est son comportement d'avant #132, et aucun test existant ne change ; l'autre cas se pose
    test par test.
14. **Une action au passage d'une trame** (étude E12, § 8) : quand la k-ième occurrence d'une suite
    d'octets a passé la ligne d'un port vers la carte, une action a lieu à cet instant, dans l'état
    de la carte — une trame sur l'USB, comme un autre client ; une coupure suivie d'un rallumage ;
    une boucle tenue ; une ligne coupée. Visée à une trame et non à un instant : un `:SrL` de l'USB
    passe entre un `:SdL` et un `:CM#` envoyés d'un seul tenant sur le port de la raquette. C'est la
    fenêtre précise des points 5 et 7 et de R6, à l'intérieur d'une séquence que la liaison joue
    d'un seul tenant. Déterministe comme le reste, l'action est celle du harnais, pas une fonction
    d'altération (`tamper`), qui tourne sous le verrou de la carte et ne peut pas écrire sur l'USB ;
    un client qui ne pose pas de déclencheur ne voit rien changer.

Ce qu'OPM demande en plus, la séance par étoiles et la maison sous l'altitude minimale, est au
contrat § 11, et tenu par `tests/opm.rs`.

## 8. Les essais sur carte

**Du contrat § 10**, ce document emploie les points 1 (délais, et taux de réponses invalides), 2
(tampon de réception), 5 et 6 (redémarrage), 7 (résidu de trame), 11 (`‹tolérance sync›`,
`‹tolérance stabilité›`), 12 (`‹tolérance cible›`), 13 et 14 (`‹délai(:A<n>#)›`, `‹délai(:AW#)›`),
15 (les drapeaux GNSS autour de la montée), 16 (l'heure de la carte sans GNSS) et 17 (l'attente
d'une trame de la raquette derrière une séquence) ; et, pour l'étape du guidage (§ 5.11), 9 (le goto
sur un goto), 10 (le décalage de vitesse constant, et la réponse de la visée), 18 (le délai d'une
trame au mouvement, `‹stabilisation›`), 19 (l'écrêtage vu sur la carte), 20 (le jeu,
`‹vitesse d'axe proche de zéro›`, `‹zone morte›`), 21 (l'erreur périodique) et 22 (l'occupation du
fil par la tenue, S101). Ces derniers se jouent sur le banc d'E-1 ; SG37 de l'étude, S101 ici, reste
une mesure.

**Ceux que ce document ajoute.** Ils s'ajoutent à la liste du contrat. Sauf mention, ils se jouent
avec un PC sur l'USB et une capture de l'UART de Cyclops. Là où la fausse monture tient déjà le fait
du firmware, l'essai ne vérifie que ce qu'elle ne reproduit pas : le cœur Teensyduino, le matériel,
l'horloge réelle.

- **D1 — Coupure du Pi en pleine trame.** Cyclops pose des cibles en boucle ; on coupe son
  alimentation au hasard, plusieurs dizaines de fois. À chaque réouverture : la réponse au `#` seul
  correspond-elle à la trame coupée (F6) ? La cible relue est-elle bien la valeur tronquée ?
- **D2 — Ce que le Pi émet en s'allumant et en s'éteignant.** Capturer la ligne pendant la mise sous
  tension et la coupure du Pi, carte branchée. Puis envoyer `:GVP#` : répond-il, ou la trame est-elle
  rejetée à cause de parasites restés dans le tampon ?
- **D3 — Demande de côté consommée en alt-az.** Le PC envoie `:SmW#` ; Cyclops fait un sync. L'octet 0
  bit 7 change-t-il ? Comment se comportent ensuite un goto et le suivi ? La consommation est tenue
  sur la fausse monture [test `point_08_a_side_request_is_invisible_then_consumed_by_cyclops_sync`] ;
  l'essai garde la question du goto et du suivi qui suivent.
- **D4 — Séance `:AA#` et sync de Cyclops.** Le PC envoie `:AA#` ; Cyclops fait un sync, suivi arrêté
  ou relancé. L'octet 99 passe-t-il à 1, et P8 bloque-t-il le sync suivant ? Tenu sur la fausse
  monture [test `point_08_an_open_aa_session_absorbs_the_next_two_syncs`] ; l'essai le confirme sur
  carte.
- **D5 — Sync au-delà d'une limite.** Le firmware est tenu sur la fausse monture : suivi arrêté, la
  grâce, l'erreur d'axe tout de suite et l'erreur de hauteur après 10 s [test
  `f8_from_a_stopped_tracking_the_altitude_check_waits_10_s`], [test
  `s36_an_axis_limit_raises_its_error_even_during_the_grace`] ; suivi actif, l'arrêt en environ
  0,25 s [test `f8_the_grace_opens_only_when_the_sync_starts_a_stopped_tracking`]. Sur carte, régler
  une hauteur minimale au-dessus de la position réelle, faire un sync de Cyclops suivi arrêté puis
  suivi actif, relire `:GXAS#` toutes les 100 ms. La grâce dure-t-elle 10 s à l'horloge du Pi, et
  l'arrêt sans grâce vient-il dans les 0,25 s ? Cela fixe `‹surveillance›` et
  `‹surveillance suivi actif›`.
- **D6 — Avance du temps sidéral.** Relire `:GXAS#` pendant une heure : l'avance du temps sidéral
  suit-elle l'horloge monotone du Pi à 1,00273791 près, et avec quelle dispersion ? Puis un `:SXT2`
  du PC : le saut est-il vu ? Cela fixe `‹tolérance horloge›`.
- **D7 — Séance par étoiles visible.** Le PC lance `:A0#` : l'octet 100 bits 0-4 change-t-il, et
  revient-il à 0 à la fin de la séance et après `:AB#` ? Tenu sur la fausse monture pour l'ouverture
  et l'abandon [test `point_08_a_star_session_shows_its_phase_and_star_in_byte_100`], et pour la
  clôture [test `the_a0_session_closes_on_a_valid_model`] ; l'essai le confirme sur carte.
- **D8 — Arrêt de Cyclops à chaque étape.** Tuer le processus, puis couper le Pi, à chaque étape du
  sync. La trame en cours part-elle entière après un plantage du processus ? Que tient la monture à
  la réouverture ?
- **D9 — La montée sur carte.** Depuis la maison, suivi arrêté, puis depuis un point quelconque,
  suivi actif : `:Sz`, `:Sa`, `:MA#`, et relire `:GXAS#` jusqu'à l'arrivée, avec et sans modèle. Quel
  écart entre le point visé et la hauteur-azimut relue à l'arrivée, et combien de temps prend une
  montée de 45° ? Cela fixe `‹tolérance montée›` et `‹durée max d'un goto›`.
- **D10 — Coupure du Pi en pleine séance.** Ouvrir une séance `:A0,r4#`, puis tuer Cyclops ou couper
  le Pi, après `:A0,r4#`, après chaque étoile, et entre la dernière étoile et `:AW#`. Au redémarrage :
  la marque est-elle là, la séance visible ou close, et la reprise du § 4.7 fait-elle ce qu'elle dit ?
- **D11 — La raquette portée derrière la liaison, monture coupée.** Le démon et la raquette tournent ;
  couper la carte, la laisser éteinte une minute, la rallumer ; puis débrancher le câble en pleine
  séance. Combien de temps la raquette met-elle à se relancer et à s'identifier, et la liaison
  rouvre-t-elle la session comme S55 à S57 le disent ? La raquette ne compte-t-elle pas d'échec
  pendant les séquences de la liaison [carte 17] ?
- **D12 — Un déplacement orphelin.** Lancer un déplacement au joystick de la raquette, puis tuer le
  démon, ou couper le câble, avant le relâché. L'axe avance-t-il sans fin, et la
  [proposition 11] l'arrête-t-elle à l'ouverture (S56, S62) ?

## 9. Compléments reportés au contrat

**Les points 1 à 13** sont des compléments que ce document apportait au contrat. La révision du
contrat du 2026-10-15 (#52) a reporté les points 1 à 10, et celle du 2026-10-17 (#127) les points 11
à 13, chacun à l'endroit qu'il corrige : le contrat fait foi sur eux. Ils gardent leur numéro, parce
qu'ils sont cités par numéro hors de ce document. Aucun point n'attend plus de report.

1. **Préconditions du sync** : P4, P7, P8 et P10, exigées aussi à l'étape 3, sont reportées au
   contrat § 6.2, étape 1, et la colonne « Cyclops » du contrat § 5.3, à l'octet 1 bit 7 et à
   l'octet 100 bits 0-4. P6 ne l'est pas : elle tombe, par arbitrage de l'humain (contrat § 0 ;
   § 4.2 ici).
2. **Octet 99, « 0-2 »** : reporté au contrat § 5.3, octet 99, et § 6.2, étape 5.
3. **Résidu de trame visible après coup** : reporté au contrat § 2.6 et à D5, point 1.
4. **Trame altérée mais acceptée, l'ensemble E** : reporté au contrat § 6.2, étape 3.
5. **Trois fenêtres résiduelles** : reporté au contrat § 6.2, « Fenêtres résiduelles ».
6. **Le motif de H6** : reporté au contrat H6, « Le motif, précisé ».
7. **La restauration permise sous une hypothèse fausse** : reporté au contrat § 6.1.
8. **L'état d'une carte redémarrée** : reporté au contrat § 7, « faire redémarrer la carte ».
9. **L'ouverture après toute perte de session, et avant chaque séquence** : reporté au contrat D5.
10. **Un `0` à `:SrL` ou `:SdL` n'est jamais un vrai refus** : reporté au contrat § 6.2, étape 2.

11. **La resynchronisation sur la maison suit toute erreur, et le parc aussi** : reporté au contrat
    H10 (« La règle générale »), § 7 (« Sans aucun client, la sécurité de la carte ») et § 9,
    constat 25, avec l'effacement de la maison ou du parc enregistrés, que la lecture du
    2026-10-17 a ajouté. La fausse monture le tient depuis #132 (§ 11, point 5).
12. **Une montée refaite vise le point de la première lecture** : reporté au contrat § 6.5, étape 5.
13. **Les résidus d'alignement qui ne répondent rien** (`:A0,`, `:A0,r`, `:A3` hors d'une séance par
    étoiles) : reporté au contrat § 2.6.

## 10. Hors de ce document

**Ce qui n'en est plus.** Ce que la liaison du démon voit et fait sur le fil quand la monture, la
raquette, la voie de l'utilisateur, le démon ou le GNSS font défaut est au § 5.10 (S55 à S64) : ce
que devient la cible de Cyclops, quelle séquence est abandonnée, ce qui est relu. La date, l'heure
et le lieu sans fix GNSS, que ce paragraphe renvoyait au ticket de la raquette, y sont aussi (S63 ;
contrat H7).

**Ce qui n'en est plus, depuis #154.** L'étape du guidage, que ce paragraphe gardait pour elle, est
inventoriée au § 5.11 (S65 à S101), sous les arbitrages de l'architecte : le goto de centrage `:MS#`,
ses refus, l'attente d'arrivée, la durée maximale d'un goto et le goto sur un goto (S65 à S69), et
les gotos d'OPM par `:MS#` (S70) ; le décalage de vitesse, sa pose, sa relecture et son annulation
(S71 à S78) ; la tenue de cible, sa reprise après une suspension (S73, [proposition 5]) et le
recadrage au relâché (S93, S94) ; Cyclops figé ou redémarré avec un décalage de vitesse appliqué
(S83 à S86) ; le décalage de vitesse effacé, remplacé ou écrêté (S75 à S77) ; le ciel perdu (S89 à
S91) ; les résidus de trame `:MS`, `:SXRr` et `:SXRd` (S79 à S82) ; le goto de centrage arrêté par un
`:Q#` de la raquette, et l'arrêt qu'il peut laisser en attente (S69 ; F12 ; [proposition 7]).

**Ce qui n'en est plus, depuis #163.** Les deux questions que ce paragraphe gardait sont
tranchées, au § 5.11 (« Ce qui a été arbitré ») : la cible qui bouge sur le ciel [H, 2026-10-17], et
le décalage de vitesse à la réouverture, annulé même le bail courant [arbitrage de l'architecte,
2026-10-18].

**Ce qui en reste.**
- **La loi de la tenue** (sa prédiction, son estimation, ses gains, sa calibration) : ce n'est pas
  une dégradation ; elle est dans l'étude E11 (§§ 2 et 3) et viendra avec le ticket K7. Ce document
  n'en garde que les paramètres (§ 3.2) et ce qu'elle fait quand les choses tournent mal.

## 11. Ce que la fausse monture devra simuler — à tenir au point 1

Cette liste est **hors du § 7**, exprès : le § 7 garde sa règle, un point = un test de
`tests/checklist.rs`, et le README de la fausse monture reste vrai. Ce qui suit est ce que les tests
du § 5.10, et les faits nouveaux du contrat, demanderont à la fausse monture ou à son banc. **À tenir
au point 1** du plan du démon (la liaison en Rust), avec ses tests. Le point 1 est découpé en quatre
pièces [architecte, 2026-10-17] : 1a, la fausse monture ; 1b, le cœur de la liaison ; 1c, le relais
de la raquette ; 1d, la voie de l'utilisateur. **Les points 1, 2 et 5 sont tenus** par 1a (#132) :
les deux simulations sont entrées au § 7 (points 12 et 13), avec leurs tests, et les quatre faits
ont les leurs. **Les points 3 et 4 sont tenus par 1c** (#147), **sans simulation nouvelle** de la
fausse monture : ce qu'ils demandaient est le banc de la liaison, pas la carte. Le § 7 ne change
donc pas.

1. **Un GNSS avec un fix.** La fausse monture n'en avait jamais : les drapeaux de l'octet 3 bits 0 à
   4 y restaient à 0. S63 demande un GNSS présent, sans fix puis avec un fix, une heure GNSS qui
   diffère de l'horloge de la carte, et la mise à l'heure de la carte une fois après son démarrage,
   à la maison (`Command_GNSS.cpp:28-57`) ; puis le fix qui tombe quand la carte quitte la maison.
   *Tenu* (#132) : § 7, point 12 ; `Board::set_gnss` de la fausse monture, ses trois tests
   `point_12_…` de `tests/checklist.rs`.
2. **L'horloge de la carte à travers un redémarrage**, réglable : ce que vaut l'heure quand la carte
   repart sans GNSS ([carte 16] ; S57, S63). *Tenu* (#132) : § 7, point 13 ; `Config::rtc_after_power_cut`
   de la fausse monture, gardée par défaut ou perdue au profit d'une heure choisie ; le test
   `point_13_the_clock_after_a_power_cut_is_kept_or_lost_as_the_test_sets_it`.
3. **La raquette portée derrière le relais de la liaison** : le banc de #82 l'avait, à travers le
   relais du driver (jusqu'au #364, qui a sorti le driver du dépôt) ; la liaison en Rust
   devra le refaire derrière le sien, avec la raquette qui se relance (S58, S59) et l'attente de ses
   trames mesurée (`relay_wait_at_board_speed` ; [carte 17]). *Tenu* (#147) : la raquette portée,
   inchangée, pilote la fausse monture à travers le binaire `cyclops-liaison`, l'effet lu sur le port
   USB du pont (`4_Firmware/shc_cyclops_teenastro/tests/liaison_tests.cpp`, job `CI / shc`, qui
   s'appelait `CI / indi-driver` jusqu'au #364) ;
   l'attente mesurée, à la vitesse de la carte par ce banc, et en temps virtuel par
   `the_wait_of_the_handsets_frames_behind_the_liaison_is_measured` ; la raquette qui se relance,
   jouée par le client de test du relais : sa connexion fermée puis rouverte
   (`deg_s58_raquette_identifiee_apres_la_monture`, `deg_s59_…`).
4. **Une connexion de la raquette coupée en pleine trame et en plein déplacement** (S59 ;
   [proposition 10]), et le démon tué en plein déplacement relayé (S62 ; [proposition 11]). *Tenu*
   (#147) : `deg_s59_raquette_redemarre_trame_coupee`, `deg_s59_raquette_coupee_en_deplacement`, et
   de bout en bout `handset_gone_in_a_move` (le banc de la raquette) ;
   `deg_s62_deplacement_orphelin_a_l_ouverture` (la liaison arrêtée, une nouvelle ouverte sur la même
   carte).
5. **Les faits du contrat que lit le code mais qu'aucun test ne tient encore** : la sécurité qui
   efface la maison ou le parc enregistrés (contrat H10, § 9 constat 25) ; `:SU#` en heures et `:MU#`
   ou `:CU#` en degrés (constat 26) ; le `:Q#` pendant l'attente d'arrivée qui laisse un arrêt en
   attente (constat 27 ; F12) ; `:MF#` sans réponse en alt-az (constat 28). *Tenu* (#132) : chacun a
   son test dans `4_Firmware/fake-mount/tests/liaison.rs`, et sa marque [test `nom`] au contrat ;
   le firmware fait ce que les constats disent, et confirme les deux qui étaient marqués [I] (le parc
   perdu à la fin de la grâce, H10 ; l'AD quinze fois trop petite, constat 26). Le GNSS du point 1 a
   corrigé le contrat sur un point : hors de la maison, le bit 0 de l'octet 3 reste à 1 (H7, § 5.3).

## 12. Qui tient chaque situation

Le point 1 du plan du démon est découpé [architecte, 2026-10-17] : **1a** la fausse monture (#132),
**1b** le processus liaison (#142 : le fil, la session, l'état, l'heure, la socket, les opérations),
**1c** le relais de la raquette, **1d** la voie de l'utilisateur ; les séquences du pointage
viennent avec le **point 3** (le sync, le sync correctif, le goto de centrage, la tenue) et le
**point 5** (OPM). Une situation partagée dit la part de 1b et celle de 1c. Les tests de 1b et de 1c
sont dans `4_Firmware/liaison/tests/degradation.rs`, ceux de la socket dans
`4_Firmware/liaison/tests/socket.rs`, ceux des gardes du relais et de la ligne d'arrêt dans
`4_Firmware/liaison/tests/relay.rs` ; le banc de la raquette à travers la liaison est
`4_Firmware/shc_cyclops_teenastro/tests/liaison_tests.cpp`. **La proposition 11, et S62 pour sa
part « déplacement orphelin à l'ouverture », sont passées de 1d à 1c**, qui pose la ligne `move
stop` de la voie (contrat § 13.1) [arbitrage de l'architecte, 2026-10-17].

**Le point 3** (le sync, le sync correctif, le goto de centrage) est découpé en briques [étude E12
§ 9 ; arbitrage de l'architecte, 2026-10-18, E12-14, et son ré-arbitrage au renvoi de #188] :
- **P3a**, ce report dans `7_Docs/` (#328) ;
- **P3b**, les faits du firmware que suppose le sync, tenus par la fausse monture (#189) : le
  déclencheur du § 7, point 14, les faits de `4_Firmware/fake-mount/tests/sync.rs` et le crible
  de R15 (`tests/sieve.rs`), marqués [test] au contrat ;
- **P3c**, les trames d'écriture du sync et du goto de centrage, sous leur forme canonique, et le
  module E ; les motifs nouveaux dans la table unique ;
- **P3d**, l'historique daté des lectures et l'encadrement (§ 4.2) ;
- **P3e**, `mount.sync`, la séquence : les étapes 0 à 8, les verdicts, la restauration, G3, P1 à
  P11 ; ses tests sont ceux qui se jouent sans action au passage d'une trame ;
- **P3f**, ce qui dépasse l'opération : la reprise (§ 4.4), la marque « sync en vol »,
  `‹N séquences›` et `‹pause›`, les suspensions, l'étape 9 ; et les tests qui demandent une action
  au passage d'une trame (§ 7, point 14) ;
- **P3g**, `mount.goto_target` (contrat § 6.3), le suivi de son goto, la garde du déplacement sans
  fin (R15), le goto vers une cible recadrée ;
- **P3h**, le pointage, sans la tenue : la demande de l'utilisateur, la décision d'un correctif, ce
  qu'il dit ; ses tests sont les `tenue_s…` du point 3. K7 n'y ajoute que la tenue.

Un test marqué « à venir, P3x » est un nom que la brique P3x écrira : il n'existe pas encore. De
même, « à venir, la boucle » et « à venir, le pointage » : un nom que la tenue (K7) écrira dans ce
processus — la boucle détient le décalage de vitesse et voit les innovations, le pointage tient la
cible, ses séquences et ce qu'il dit [décision 1, #341]. Un
test sans cette marque existe dans les suites citées.

**L'étape du guidage** (§ 5.11, S65 à S101) a ses tickets [étude E11 §§ 5.9 et 9 ; son ordre
arbitré par l'architecte, 2026-10-17] : **K3**, les faits du firmware qu'elle suppose, tenus par la
fausse monture (l'effet immédiat d'une trame `:SXR…`, le recalcul à la seconde, l'écrêtage, la
consigne gelée pendant le jeu, le suivi pendant un déplacement, le décalage de vitesse pendant un
goto) ; **K4**, l'opération du décalage de vitesse dans la liaison (contrat § 6.4 : la pose, la
relecture, l'annulation, le bail, la marque, la signature, l'état et ses événements, les refus),
**tenue par ses tests** (#163, `4_Firmware/liaison/tests/degradation.rs`, ci-dessous) ; **K7**, la
tenue dans le pointage, jouée sur le banc hôte (K6) ; et **le superviseur**, qui relance un
processus figé, écrit (#304, `7_Docs/contrat-superviseur.md`). Les tests de K7 n'existent pas encore.
La part de la liaison dans le goto de centrage (S65 à S68 : la réponse de `:MS#` décodée, le
`:MS#` jamais sur un goto relu ni sur une spirale, l'arrivée suivie et publiée) vient avec son
opération, `mount.goto_target` (contrat § 6.3) : elle est cadrée au point 3, brique P3g (étude E12
§§ 4.3, 9).

| Situation | Qui la tient | La part de chacun, et ses tests |
|---|---|---|
| S01 muette à l'ouverture | 1b | tout : `deg_s01_muette_ouverture` |
| S02 muette en session, hors séquence | 1b | tout : `deg_s02_muette_en_session` |
| S03 muette pendant une séquence | point 3 (P3f : la reprise, § 4.4 ; P3h : le correctif) ; 1b | la perte de session, l'opération répondue et jamais rejouée (1b) : `deg_s03_operation_interrompue_par_une_monture_muette` ; la séquence perdue et sa reprise : `deg_s03_muette_avant_cm`, `deg_s03_muette_apres_cm`, `deg_s03_muette_pendant_restauration`, `deg_s03_reprise_restaure_t0_a_la_reouverture`, `deg_s03_reprise_ne_restaure_pas_une_carte_redemarree` (à venir, P3f) ; le correctif demandé sur un sync inconnu : `tenue_s03_sync_inconnu_demande_un_correctif` (à venir, P3h) |
| S04 réponse en retard | 1b pour une lecture ; point 3 (P3e) pour une écriture | D4 jusqu'à un `:GXAS#` valide : `deg_s04_reponse_tardive_lecture` (1b) ; une écriture tardive vue à la relecture, jamais renvoyée : `deg_s04_reponse_tardive_ecriture` (à venir, P3e) |
| S05 lenteur durable | point 3 (P3f) ; 1b | les échecs et les pertes de session comptés et publiés (`exchanges`, 1b) ; le compte des séquences ratées et la pause, à la liaison : `deg_s05_lenteur_durable`, `deg_s05_pause_apres_n_sequences_ratees`, `deg_s05_pointage_relance_trouve_la_pause` (à venir, P3f) |
| S06 octets inattendus | 1b | tout : `deg_s06_octets_orphelins` |
| S07 réponse invalide | 1b pour `:GXAS#` ; point 3 (P3e) pour le `0` d'une pose | `deg_s07_gxas_somme_fausse` (1b) ; `deg_s07_srl_repond_zero` (à venir, P3e) |
| S08 réponse d'un caractère altérée | point 3 (P3e) | `deg_s08_un_lu_zero`, `deg_s08_zero_lu_un` (à venir, P3e) |
| S09 trame altérée en route | point 3 (P3c, P3e) | E contre la carte, le différentiel : `deg_s09_ensemble_e_contre_la_carte` (à venir, P3c) ; dans une séquence : `deg_s09_srl_chiffre_altere_accepte`, `deg_s09_diese_perdu_trame_collee`, `deg_s09_deux_points_perdu`, `deg_s09_lettre_change_de_coordonnee` (à venir, P3e) ; une lettre de commande changée : R15, ci-dessous |
| S10 le `#` de l'ouverture fait répondre la carte | 1b ; points 3 et 5 | la réponse attendue, classée (F6) et publiée avec les lectures qui suivent, `:GXAn#` compris : `deg_s10_residu_cm_rejoue`, `deg_s10_residu_srl_tronque`, `deg_s10_residu_lecture`, `deg_s10_residu_ma_rejoue`, `deg_s10_residu_alignement` ; le sync correctif qu'un `N/A#` fait demander : `tenue_s10_residu_cm_demande_un_correctif` (à venir, P3h) ; la reprise d'une séance au point 5 |
| S11 redémarrage de la carte | 1b hors séquence ; point 3 (P3f) en séquence | `deg_s11_redemarrage_carte_hors_sequence` (1b) ; `deg_s11_redemarrage_carte_en_sequence` (à venir, P3f) |
| S12 version inattendue | 1b | tout : `deg_s12_version_autre`, `deg_s12_nom_autre`, `deg_s12_version_tronquee`, `h1_accepte_1_6_11_et_1_6_12_seulement` |
| S13 ligne partagée ou bruitée | 1b ; point 3 | la détection, D4, le taux publié : `deg_s13_ligne_bruitee` ; la lecture seule « échecs répétés » : les tests de S05 (à venir, P3f) |
| S14 moteurs coupés ; un type non alt-az, non bloquant | 1b ; point 3 | H4 lue et publiée : `deg_s14_moteurs_coupes` ; le type de monture lu et publié, rien de refusé pour lui (#201) : `deg_s14_monture_allemande_publiee_sans_refus` ; une hypothèse rompue en séquence, le chemin d'abandon et la restauration : `deg_s14_hypothese_rompue_en_sequence_restaure` (à venir, P3e) |
| S15 réfraction activée | 1b ; point 3 | H5 à l'ouverture, relue toutes les `‹période de reprise›` : `deg_s15_refraction_a_l_ouverture` ; aux étapes 0 et 8 : `deg_s15_refraction_pendant_sequence` (à venir, P3e) |
| S16 recalage par codeurs | 1b ; point 3 | H6 à l'ouverture et le push-to à toute lecture : `deg_s16_mode_recalage_a_l_ouverture` ; en séquence : `deg_s16_pushto_pendant_sequence`, `deg_s16_mode_recalage_change` (à venir, P3e) |
| S17 l'heure de la carte saute | point 3 (P3d, P3e) ; 1b | l'heure de chaque lecture publiée (`time`, 1b) ; R-horloge sur la fenêtre d'encadrement : `deg_s17_heure_saute_pendant_la_pose` (à venir, P3d) ; dans la séquence : `deg_s17_heure_saute_avant_cm`, `deg_s17_heure_saute_apres_cm` (à venir, P3e) |
| S18 le lieu change | point 3 ; 1b ; 1c | le lieu relu à chaque ouverture et par `mount.check` (1b) ; après une trame de site relayée, relu aussitôt (1c) : `deg_s18_site_relaye_relu`, `a_relayed_setting_is_read_again_before_the_next_publication` ; le chemin d'abandon et le sync correctif : `deg_s18_changement_de_site`, `deg_s18_changement_de_site_en_mouvement`, `deg_s18_lieu_change_a_la_maison_pendant_sequence` (à venir, P3e) |
| S19 séance `:AA#` d'un autre client | point 3 ; 1c | relayée par la raquette, les syncs du pointage suspendus, la séance fermée à la relecture (1c) : `deg_s19_seance_aa_relayee_suspend_les_syncs`, `deg_s59_raquette_redemarre_seance_aa_ouverte` ; un sync absorbé (5a), une référence qui bloque (P8) : `deg_s19_seance_aa_absorbe_un_sync`, `deg_s19_reference_prise_bloque` (à venir, P3e) |
| S20 un autre client pose une cible | point 3 (P3f) | un test par fenêtre du tableau de S20, l'autre client au passage d'une trame (§ 7, point 14) : `deg_s20_cible_autre_client_fenetre_avant_etape_1`, `deg_s20_cible_autre_client_fenetre_prise`, `deg_s20_cible_autre_client_fenetre_entre_etapes_2_et_3`, `deg_s20_cible_autre_client_fenetre_entre_etapes_3_et_4`, `deg_s20_cible_autre_client_fenetre_entre_etapes_4_et_5`, `deg_s20_cible_autre_client_fenetre_restauration`, `deg_s20_cible_autre_client_fenetre_entre_etapes_6_et_7` (à venir, P3f) |
| S21 un autre client synchronise | point 3 (P3d, P3e) | `deg_s21_sync_autre_avant_sequence`, `deg_s21_sync_autre_apres_cm` (à venir, P3e) ; l'encadrement : `deg_s21_sync_autre_entre_les_lectures_d_encadrement`, `deg_s21_pose_non_encadree_refusee` (à venir, P3d) |
| S22 un autre client lance un goto, ou l'arrête | point 3 (P3e) | `deg_s22_goto_autre_pendant_sequence`, `deg_s22_goto_court_entre_deux_lectures` (à venir, P3e) |
| S23 le suivi s'arrête | point 3 (P3e) | `deg_s23_suivi_arrete_bloque_correctif`, `deg_s23_suivi_arrete_pendant_sequence`, `deg_s23_securite_arrete_suivi` (à venir, P3e) |
| S24 la vitesse de suivi change | point 3 (P3d, P3e) | `deg_s24_vitesse_lunaire_sync`, `deg_s24_vitesse_forte_bloque` (à venir, P3e) ; un décalage de vitesse non nul dans la fenêtre : `deg_s24_decalage_de_vitesse_dans_la_fenetre_refuse` (à venir, P3d) |
| S25 guidage, axe, spirale d'un autre client | point 3 (P3e) | `deg_s25_guidage_autre`, `deg_s25_spirale_premier_tour` (à venir, P3e) |
| S26 parc, maison, modèle remis à zéro | point 3 (P3f) | `deg_s26_parc_pendant_sequence`, `deg_s26_maison_apres_cm`, `deg_s26_modele_remis_a_zero` (à venir, P3f) |
| S27 séance par étoiles d'un autre client | points 3 (P3e) et 5 | `deg_s27_seance_etoiles_bloque` (à venir, P3e) ; OPM, le point 5 |
| S28 un autre client demande un côté de pilier | point 3 (P3e, P3f) | le verdict 5b : `deg_s28_cote_de_pilier_consomme` (à venir, P3e) ; les syncs suspendus jusqu'au retour du côté, même pour un pointage relancé : `deg_s28_syncs_suspendus_jusqu_au_retour_du_cote` (à venir, P3f) |
| S29 les hauteurs limites | point 3 | ceux de S36 |
| S30 sans effet sur le sync | point 3 (P3e) | `deg_s30_precision_basculee` (à venir, P3e) |
| S31 redémarrage commandé qui change le type | 1b | tout : `deg_s31_redemarrage_commande_change_le_type` |
| S32 Cyclops redémarre hors séquence | 1b | tout : `deg_s32_redemarrage_cyclops_hors_sequence` |
| S33 Cyclops redémarre en séquence | point 3 (P3f) ; 1b | la liaison ne vide jamais son tampon d'émission, ni à l'ouverture du port ni à sa fermeture (`4_Firmware/liaison/src/wire.rs`) : `deg_s33_tampon_d_emission_jamais_vide`, sur un pseudo-terminal (la ligne de la fausse monture n'a pas de tampon du noyau) ; la liaison arrêtée à chaque échange, puis relancée, avec et sans `/run` (la marque « sync en vol », R3) : `deg_s33_redemarrage_cyclops_a_chaque_etape`, `deg_s33_liaison_relancee_restaure_t0_par_la_marque` (à venir, P3f) ; [essai D1], [essai D8] |
| S34 Cyclops se fige hors séquence | 1b | tout : `deg_s34_gel_hors_sequence` |
| S35 Cyclops se fige en séquence | point 3 (P3e) ; 1b | le gel dit (`loop_froze`, 1b) ; `deg_s35_gel_avant_cm`, `deg_s35_gel_avant_restauration` (à venir, P3e) |
| S36 le sync hors des limites | point 3 (P3e, P3f) | `deg_s36_sync_hors_limite`, `deg_s36_sync_hors_limite_suivi_actif`, `deg_s36_limite_d_axe_vue_a_l_etape_5` (à venir, P3e) ; l'étape 9 dans la liaison : `deg_s36_surveillance_publiee_a_l_echeance` (à venir, P3f) |
| S37 la tolérance du sync manquée | point 3 (P3e) | `deg_s37_tolerance_sync_manquee` (à venir, P3e) ; la suspension qui suit : les tests de S05 (à venir, P3f) |
| S38 à S41, S43 à S46, S48 à S53 | point 5 | — |
| S42, S47 la session perdue pendant la montée, pendant la séance | point 5 ; 1b | la perte de session elle-même, et la réouverture : S02 |
| S54 un sync correctif refusé par P11 | point 3 (P3e, P3h) | le refus `tracking_stopped`, rien d'écrit : `deg_s54_correctif_refuse_par_p11` (à venir, P3e) ; la demande de l'utilisateur qui suit : `tenue_s54_demande_utilisateur_apres_refus` (à venir, P3h) |
| S55 la monture muette au démarrage du démon | 1b ; 1c ; 1d | la liaison hors session, aucune heure lue : `deg_s55_monture_muette_au_demarrage_du_demon`, `deg_s01_muette_ouverture` (1b) ; la raquette derrière, ses trames relayées entre deux ouvertures, sans réponse (1c) : `deg_s55_raquette_derriere_une_monture_muette` ; les refus de la voie, 1d |
| S56 la monture muette en cours de séance | 1b ; point 3 ; 1c ; 1d | la perte de session, la réouverture qui relit tout : `deg_s56_reouverture_relit_tout` (1b) ; la raquette sans réponse, ses échecs comptés (1c) : `deg_s56_raquette_sans_reponse` ; le déplacement de la raquette resté sans arrêt, la proposition 11 (1c) : `deg_s62_deplacement_orphelin_a_l_ouverture` ; la cible gardée : `tenue_s56_monture_muette_cible_gardee` (à venir, P3h) ; la séquence perdue, S03 ; le déplacement de la voie arrêté à la réouverture, 1d |
| S57 la carte redémarre | 1b ; 1c ; point 3 | le redémarrage vu, tout relu, l'origine de l'heure oubliée : `deg_s57_alimentation_coupee_carte_redemarree`, `deg_s11_redemarrage_carte_hors_sequence` (1b) ; le réglage relayé qui redémarre la carte, `:GVP#` vérifié, la session perdue et rouverte (1c) : `deg_s57_reglage_relaye_redemarre_la_carte` ; une séquence en cours, S11 (à venir, P3f) ; la cible lâchée, celle de la tenue : `deg_s57_alimentation_coupee_en_tenue`, `tenue_s87_carte_redemarree_lache` (à venir, K7) |
| S58 la raquette non identifiée | 1c | tout : `deg_s58_raquette_non_identifiee_monture_muette`, `deg_s58_raquette_identifiee_apres_la_monture` ; de bout en bout, la raquette portée identifiée à travers la liaison : `startup` du banc de la raquette |
| S59 la raquette redémarre | 1c | tout : `deg_s59_raquette_redemarre_trame_coupee`, `deg_s59_raquette_coupee_en_deplacement`, `deg_s59_raquette_redemarre_seance_aa_ouverte` ; de bout en bout : `handset_gone_in_a_move` du banc de la raquette |
| S60 une trame de la raquette ou de la voie pendant une séquence | 1c ; 1d ; 1b ; point 5 | la sérialisation, et l'attente mesurée et publiée : `the_wait_behind_the_line_is_measured_and_published` (1b) ; la trame de la raquette derrière une opération, son attente publiée (1c) : `deg_s60_trame_raquette_attend_la_fin_de_la_sequence`, `the_wait_of_the_handsets_frames_behind_the_liaison_is_measured`, `relay_wait_at_board_speed` du banc ; entre deux étoiles, le point 5 ; la voie, 1d |
| S61 un goto, un parc ou un sync de la raquette pendant une séquence | 1c ; points 3 et 5 | la proposition 3 sur un goto déjà lancé, sans séquence du pointage (1c) : `deg_s61_goto_raquette_pendant_un_goto_repond_5` ; la proposition 7 publiée : `proposition_07_a_q_during_a_goto_lets_go` ; pendant un sync, la trame qui attend la fin de la séquence : `deg_s61_parc_raquette_pendant_un_sync` (à venir, P3e) ; pendant une montée, une séance : `deg_s61_goto_raquette_pendant_la_montee`, `deg_s61_sync_raquette_entre_deux_etoiles`, `deg_s61_arret_raquette_pendant_l_attente_d_arrivee` (point 5) |
| S62 le démon redémarre en séquence | points 3 et 5 ; 1b ; 1c | l'heure à travers le redémarrage (proposition 2) : `deg_s63_demon_redemarre_hors_de_la_maison` (1b) ; le déplacement orphelin à l'ouverture, la proposition 11 (1c) : `deg_s62_deplacement_orphelin_a_l_ouverture`, `proposition_11_a_move_the_relay_holds_is_not_an_orphan` ; la séquence de sync, comme S33 : `deg_s62_demon_redemarre_en_sync` (à venir, P3f) ; la séance : `deg_s62_demon_redemarre_en_seance` (point 5) |
| S63 le GNSS, l'heure non établie | 1b ; 1c ; points 3 et 5 | les origines, l'heure publiée et l'écart de l'horloge du Pi, la proposition 2, le point d'entrée du réglage à la main : `deg_s63_sans_fix_heure_non_etablie`, `deg_s63_fix_a_la_maison_heure_etablie`, `deg_s63_sortie_de_la_maison_sans_fix`, `deg_s63_demon_redemarre_hors_de_la_maison`, `entree_du_reglage_a_la_main_pour_1c` (1b) ; le réglage relayé, classé et passé au point d'entrée (1c) : `deg_s63_reglage_a_la_main_relaye` ; les refus `no_time_site` du sync et du goto de centrage, au pointage : `tenue_s63_sans_heure_sync_et_centrage_refuses` (à venir, P3h) ; celui d'OPM : `deg_s63_sans_fix_opm_refuse` (point 5) |
| S64 une trame de la voie refusée par la carte | 1d | — |
| S65 à S67 le goto de centrage refusé, tardif, non centré | la liaison (P3g, `mount.goto_target`) ; K7 | la réponse de `:MS#` décodée, chaque code du contrat § 4.8 : `deg_s65_reponse_de_ms_decodee` (à venir, P3g) ; aucun `:MS#` sur une spirale relue : `deg_s65_ms_refuse_pendant_une_spirale` (à venir, P3g) ; le goto suivi à ses lectures, son arrivée publiée, jamais `:Q#` : `deg_s66_arrivee_suivie_et_publiee_sans_q` (à venir, P3g) ; l'écart à l'arrivée publié : `deg_s67_ecart_a_l_arrivee_publie` (à venir, P3g) ; la suite, la tenue : `tenue_s65_goto_refuse_sous_l_horizon`, `tenue_s65_goto_refuse_axe_occupe`, `tenue_s66_arrivee_trop_longue`, `tenue_s67_centrage_impossible_puis_continu` (K7) |
| S68 un goto sur un goto | 1c ; la liaison (P3g) | la [proposition 3], tenue par le relais (1c) : `deg_s61_goto_raquette_pendant_un_goto_repond_5` ; le `:MS#` de Cyclops jamais sur un goto relu : `deg_s68_centrage_ne_part_pas_sur_un_goto_relu` (à venir, P3g) |
| S69 le goto de centrage arrêté par la raquette | 1c ; K7 | le lâcher publié (1c) : `proposition_07_a_q_during_a_goto_lets_go` ; le lâcher et la relance unique : `tenue_s69_q_de_la_raquette_lache`, `tenue_s69_goto_suivant_arrete_relance_une_fois` (K7) |
| S70 les gotos d'OPM par `:MS#` | point 5 | `tenue_s70_goto_d_opm_par_ms_refuse_puis_trop_long`, et les tests d'OPM avec `:MS#` (point 5) |
| S71, S72, S74, S78 la relecture, `:SXRd` refusé, le mode, une valeur refusée | K4 ; K7 pour la suite | la relecture jugée, la réponse rendue, les refus sans trame : `deg_s71_relecture_differente_repose_une_fois`, `deg_s72_sxrd_refuse_sur_equatoriale`, `deg_s74_mode_relu`, `deg_s78_nan_refuse_rien_ne_part` (K4) ; une allemande compensée sur deux axes, la pose relue comme en alt-az : `pose_sur_allemande_compensee_sur_deux_axes_relue_comme_en_alt_az` (#201) ; l'annulation permise sous une hypothèse rompue (contrat § 6.1) : `deg_s72_annulation_permise_sous_une_hypothese_rompue` (K4) ; la suspension et ses motifs, K7 |
| S73 le suivi arrêté | K7 ; 1b, 1c | le suivi relu et le `:Td#` classé, déjà publiés (1b, 1c) ; `tenue_s73_td_suspend_puis_reprend` (K7) |
| S75 le décalage de vitesse effacé | K7 ; 1c | le geste classé (1c) ; `tenue_s75_tl_relaye_pendant_une_tenue` (K7) |
| S76 le décalage de vitesse d'un autre client | K4 ; K7 | la relecture et son propriétaire, la marque effacée : `deg_s76_decalage_d_un_autre_client` (K4) ; la suspension, K7 |
| S77 l'écrêtage | K7 | `tenue_s77_passage_pres_du_zenith` (banc hôte) ; [carte 10], [carte 19] |
| S79 à S81 les résidus `:SXRr`, `:SXRd` | K4 ; 1b | la réponse au `#` classée (1b, S10) ; la marque à l'ouverture : `deg_s79_residu_sxr_tronque`, `deg_s80_residu_sxr_complet`, `deg_s81_residu_sans_virgule_annule_a_l_ouverture` (K4) |
| S82 le résidu `:MS` | 1b ; K7 | la réponse au `#` classée, comme pour `:MA` : `deg_s10_residu_ma_rejoue` (1b) ; `tenue_s82_goto_en_retard_a_l_ouverture` (K7) |
| S83, S84 la boucle figée, morte ou relancée | K4 ; le superviseur | le bail : `deg_s83_bail_expire_annule`, `deg_s84_pointage_relance_ne_renouvelle_pas` (K4) ; la relance de la boucle figée, le superviseur (`7_Docs/contrat-superviseur.md` § 6, `a_frozen_process_is_killed_then_restarted`) |
| S85 la liaison figée ou morte | K4 ; le superviseur | la marque : `deg_s85_liaison_relancee_annule_le_decalage_marque` (K4) ; le signe de vie, tenu par 1b (`the_heartbeat_stops_when_the_loop_freezes`), et la relance, le superviseur (`7_Docs/contrat-superviseur.md` § 6) |
| S86 le Pi redémarré | K4 | la signature : `deg_s86_pi_redemarre_decalage_signe_annule`, `deg_s86_pi_redemarre_decalage_d_un_autre_laisse` (K4) ; R12 |
| S87 la carte redémarre pendant une tenue | 1b ; K4 ; K7 | le redémarrage vu (1b, S57) ; la marque effacée : `deg_s87_marque_effacee_carte_redemarree` (K4) ; le lâcher : `tenue_s87_carte_redemarree_lache` (K7) ; et `deg_s57_alimentation_coupee_en_tenue`, nommé par S57 (à venir, K7) |
| S88 la session perdue pendant une tenue | 1b ; K4 ; K7 | la perte et la réouverture (1b, S56) ; le décalage de vitesse marqué, annulé à la réouverture, bail courant ou non : `deg_s88_session_perdue_decalage_marque_annule_a_la_reouverture` (K4), et R14 : `deg_r14_decalage_pose_pendant_la_coupure_annule` (K4) ; `tenue_s88_session_perdue_puis_reprise` (K7) |
| S89 le ciel perdu, la tenue à l'aveugle | K7 : la boucle ; 1b | la configuration de la carte et son changement, déjà publiés (`configuration_changed`, 1b, #370) ; l'aveugle sans délai, le bail renouvelé à chaque pose, l'anticipation arrêtée par une perte de validité, la carte seule sans fiche : `tenue_s89_nuage_puis_retour`, `tenue_s89_camera_absente`, `tenue_s89_aveugle_sans_delai_tant_que_la_fiche_vaut`, `tenue_s89_configuration_changee_sans_ciel`, `tenue_s89_angle_moteur_perdu_arrete_l_anticipation`, `tenue_s89_sans_fiche_annule_et_suspend` (à venir, la boucle) ; le bail qui expire sous une boucle morte, aveugle ou non : `deg_s83_bail_expire_annule` (K4) |
| S90 la résolution aberrante, l'écart inexpliqué, la demande de reprise | K7 : la boucle, le pointage ; la liaison (P3e) | le saut écarté, le petit saut rattrapé, les termes de phase douteux : `tenue_s90_saut_isole_ecarte`, `tenue_s90_petit_saut_rattrape_en_continu`, `tenue_s90_phase_douteuse_sans_anticipation` (à venir, la boucle) ; le choc relocalisé sans mouvement, le sync impossible, le choc au retour du ciel, la reprise sur la seule demande et son refus : `tenue_s90_choc_relocalise_sans_mouvement`, `tenue_s90_choc_sync_impossible_rien_n_est_ecrit`, `tenue_s90_choc_au_retour_du_ciel`, `tenue_s90_reprise_sur_demande_seulement`, `tenue_s90_reprise_refusee_sans_resolution` (à venir, le pointage) ; le sync lui-même et ses refus, ceux de `mount.sync` (P3e) |
| S91 à S100 la latence, les autres contrôleurs, les gestes, la tenue | K7 ; 1b, 1c | le guidage décodé (1b) et les gestes classés (1c), déjà publiés ; les tests `tenue_s91_…` à `tenue_s100_…` du § 5.11 (K7), dont ceux de S100 sur le rattrapage : `tenue_s100_rattrapage_a_la_borne_n_est_pas_une_divergence`, `tenue_s100_rattrapage_trop_long_alarme_sans_goto` (à venir, la boucle) ; le goto de centrage vers une cible recadrée (S93, S94), « poser C, `:MS#`, restaurer T0 » (contrat § 6.3) : `deg_s94_centrage_vers_la_cible_recadree_restaure_t0` (à venir, P3g) |
| S101 une trame de la raquette pendant l'opération | 1b ; 1c | la sérialisation et l'attente publiée, déjà tenues (S60) ; l'occupation du fil, une mesure : [carte 22] |
| G3 (§ 1) l'âge d'une résolution, vérifié par la liaison | point 3 (P3e) | l'âge mesuré au retour de `:CM#` ; une résolution trop vieille refusée sans trame : `deg_g3_age_mesure_au_retour_de_cm`, `deg_g3_resolution_trop_vieille_refusee_sans_trame` (à venir, P3e) |
| R2, R6 (§ 6) les fenêtres de prise, de restauration, du sync | point 3 (P3f) | R2 : `deg_s20_cible_autre_client_fenetre_prise`, `deg_s20_cible_autre_client_fenetre_restauration` (à venir, P3f) ; R6 : `deg_r6_sync_autre_dans_la_fenetre`, `deg_r6_maison_dans_la_fenetre`, `deg_r6_suivi_arrete_dans_la_fenetre` (à venir, P3f) |
| R3 révisé (§ 6) le Pi qui s'arrête en séquence | point 3 (P3f) | les tests de S33 (à venir, P3f) ; [essai D8] |
| R7, R8 (§ 6) | point 3 (P3e) | R7 : `deg_s35_gel_avant_cm` (à venir, P3e) ; R8 : `deg_r8_gxas_deux_octets_compenses` (à venir, P3e) |
| R15 (§ 6) une trame changée d'un octet en une autre commande | P3b ; point 3 (P3e, P3g) | les faits du firmware, tenus par P3b (#189) : `r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists`, `one_byte_turns_srl_into_su_which_stores_the_user_position_and_answers_1`, `one_byte_turns_srl_into_sn_which_writes_the_site_name`, `one_byte_turns_cm_into_cu_which_poses_the_target_and_syncs`, `one_byte_turns_ms_into_mn_a_move_without_end` ; ce que la liaison en fait : `deg_r15_srl_change_en_su_ecrit_la_position_utilisateur`, `deg_r15_cm_change_en_cu_remplace_la_cible` (à venir, P3e), `deg_r15_ms_change_en_mn_arrete_aussitot` (à venir, P3g) |

*Remplace, ligne S83, S84, « le pointage figé, mort ou relancé » et « la relance du pointage
figé » : la boucle pose le décalage de vitesse [décision 1, #341 ; contrat de la conduite § 12,
E7]. Le nom du test ne change pas.*
*Remplace la ligne « S89 à S100 le ciel, les autres contrôleurs, les gestes, la tenue », par
« S89 », « S90 » et « S91 à S100 » : S89 et S90 sont réécrites, et leurs tests rangés par brique ;
`tenue_s90_choc_puis_goto`, que rien n'a écrit, n'a plus d'objet [H et A 2026-10-24 ;
`plans/survie.md` §§ 5.1, 5.4].*

Les `[carte n]` qui restent pour la liaison : 1 (les délais, `‹silence›`, `‹N échecs›`, et
`‹délai freinage›`, que la vitesse de rappel fixe), 2 (le tampon de réception), 5 et 6 (la ligne
pendant un redémarrage, sa durée), 7 (le résidu), 16 (l'heure de la carte à travers une coupure), 17
(l'attente d'une trame de la raquette derrière la liaison : mesurée sur l'hôte derrière le trafic de
1c, elle s'allongera avec les séquences du pointage) ; et les essais D1, D2, D6, D8, D11, D12. Pour
l'étape du guidage : 9, 10, et 18 à 22, sur le banc d'E-1 (ticket K9) ; 22 décide aussi si le bail se
renouvelle sans trame (contrat § 6.4).
