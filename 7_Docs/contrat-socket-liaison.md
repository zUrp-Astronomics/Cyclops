# Contrat de la socket de la liaison

**Date** : 2026-10-17
**Dernière révision** : 2026-10-25
**Statut** : actif — contrat de la socket locale du processus liaison (`4_Firmware/liaison/`), de
son relais de la raquette (§ 10) et de l'opération du décalage de vitesse (§ 4.5, #163) ; le sync et
le goto de centrage, écrits avant leur code (§§ 4.6, 4.7, #328) ; le droit de commande, écrit avant
son code (§ 4.8, #341) ; la lecture de la mise en service, codée (§ 4.9, #363, version `2.1`), et
son opération, écrite avant son code (§ 4.9, #354) ; la configuration de la carte, codée (§§ 3.1,
3.2, #370, version `2.2`) ; la voie de l'utilisateur (1d) s'y ajoutera
(§ 10.7)
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-teenastro.md` (§ 0),
`7_Docs/degradation-sync-teenastro.md` (§ 12), `CLAUDE.md`, `4_Firmware/liaison/README.md`,
`4_Firmware/messages/README.md`, `4_Firmware/messages/src/liaison.rs`,
`7_Docs/contrat-superviseur.md`, `7_Docs/contrat-camera-solveur.md`,
`7_Docs/contrat-conduite.md`, `7_Docs/contrat-mise-en-service.md`
**Dérivé de** : `7_Docs/contrat-teenastro.md` (« CT ») et `7_Docs/degradation-sync-teenastro.md`
(« la dégradation ») ; la note d'architecture de l'atelier (`plans/architecture-processus.md`,
« Les frontières » et « Suite donnée à la relecture (#133) », Q1, Q2, Q5, Q7, Q8, I3), l'étude E9
(§ 5.1, § 5.4, « Suite donnée ») et l'étude E10 (§ 5.2, § 6.3, § 8.1, A5 à A7), tenues hors de ce
dépôt ; le code de la liaison et ses tests contre la fausse monture ; pour la révision #154, l'étude
E11 (§ 7.1) et ses arbitrages par l'architecte (E11 § 11), tenus hors de ce dépôt ; pour la
révision #328, l'étude E12 (§§ 2 à 5) et ses arbitrages par l'architecte et les réponses de l'humain
(E12 §§ 11 et 11.1), et l'arbitrage de l'architecte du 2026-10-23 sur l'âge d'une résolution, tenus
hors de ce dépôt ; `7_Docs/contrat-camera-solveur.md` (§ 2.4, la date d'une trame) ; pour la révision #341, la
machine à états de l'atelier (`plans/machine-etats.md`) et les décisions 1 à 3 de l'architecte du
2026-10-23, tenues hors de ce dépôt, et `7_Docs/contrat-conduite.md` ; pour la révision #354,
`7_Docs/contrat-mise-en-service.md`

## 0. Lire ce contrat

**Qui il lie.** La liaison est un processus de Cyclops : `cyclops-liaison`
(`4_Firmware/liaison/`), le seul écrivain du fil de la carte TeenAstro (CT § 0, H2). Ce contrat dit
ce qu'elle publie et ce qu'elle accepte sur sa **socket locale**, à qui la lit : le pointage
(points 2, 3 et 5 du plan du démon), le HAT et la webapp (points 4 et 6), et un superviseur, pour
son signe de vie. Ce qui passe sur le fil de la carte est au CT ; ce que la liaison fait quand le fil,
la carte ou elle-même tournent mal est à la dégradation.

**Les messages** sont ceux de la crate commune `cyclops-messages` (`4_Firmware/messages/`), versionnée,
sans runtime imposé : le `hello` et sa version, les états en dernière valeur, les événements
numérotés, les requêtes d'opération et leurs réponses, **la table unique des motifs**, le signe de
vie. Ce contrat en dit l'usage par la liaison ; la crate en dit la forme (son README, sa
documentation).

**Marques.** Sans marque : tenu par le code de la liaison, à l'endroit cité. **[test `nom`]** : tenu
par le test `nom` des suites de la liaison (`4_Firmware/liaison/tests/`), qui tournent contre la
fausse monture, ou de la crate des messages (`4_Firmware/messages/tests/`) ; **[banc `nom`]** : par le
test `nom` du banc de la raquette à travers la liaison (`4_Firmware/shc_cyclops_teenastro/tests/
liaison_tests.cpp`, job `CI / shc`), le binaire `cyclops-liaison` branché sur le pont de la
fausse monture. *Remplace « job `CI / indi-driver` » : le job a pris le nom de la raquette quand le
driver INDI est sorti du dépôt [#364].* **[I]** : inféré, avec
son motif. **[carte n]** : le point n du CT § 10.

**Les instants** sont comptés sur `CLOCK_BOOTTIME`, en nanosecondes, champs `…_ns` : l'horloge
commune aux processus (architecture, « Les frontières » ; I3). L'heure de la carte est en secondes
depuis l'époque Unix.

**La version du protocole** est `2.4` (`cyclops_messages::PROTOCOL`, #394) : `2.3` et les bornes
des clients de la liaison — le motif `over_limit` (§ 5), les événements `client_refused` et
`client_closed` (§ 3.2), l'état `socket` (§ 3.1), et, au relais, les champs `queued_peak`,
`outbox_peak_bytes`, `closed_not_reading`, `nodelay_failures` et `nodelay_error` de l'état `relay`
(§ 10.4), `count` de `handset_refused`, `cause` de `handset_disconnected`, `nodelay_error` de
`handset_connected` (§ 10.5) ; des ajouts, une mineure (§ 10.7) ; rien de ce qui existait ne change
de sens. `2.3` (#395) est `2.2` et
l'annulation de l'ouverture qui reste due — le champ `cancel_due` de l'état `rate_offset` et
l'événement `rate_offset_cancel_due` (§ 4.5) — et `time.system_clock.last_error`, qui dit le retrait
raté du fichier de l'origine comme son écriture ratée (§ 8) ; trois ajouts, une mineure (§ 10.7) :
un client `2.2` ignore le champ et l'événement, et lit `last_error` comme avant, une erreur du
fichier. `2.2` (#370) est `2.1` et la
configuration de la carte — l'état `configuration`, la configuration des moteurs que lit `:GXCS#`,
par axe, dans la forme `V` de la fiche, et l'événement `configuration_changed` (§§ 3.1, 3.2 ;
`7_Docs/contrat-enregistrement.md` § 10, S1 et S2) ; deux ajouts, une mineure (§ 10.7). La mise en
service y lit ses micropas dans le même `:GXCS#` : ses noms et leur sens ne changent pas. `2.1`
(#363) est `2.0` et la lecture de la mise en service — l'état `commissioning` sans `operation`,
l'action `mount.read_commissioning`, l'événement `commissioning_read`, `‹relecture mise en service›`
(§ 4.9) ; la première action ajoutée en mineure de `2.x`, qui a ramené le `since` des opérations
(§ 10.7). `2.0` (#310) est `1.3` sans le
réglage de l'horloge du système — l'événement `system_clock` et les champs `setting`, `last_set_at_ns` et
`last_set_utc` de `time.system_clock` retirés (§ 8). Un retrait fait une version majeure (§ 10.7) :
un client `1.x` est fermé dès son `hello` (§ 2). Son histoire : `1.0` (#142) ; ajoutés par 1c
(`1.1`, #147), les champs `model`, `handset` et `relay` de l'état, les événements du relais et de
la ligne d'arrêt, le champ `source` d'`exchange_failed` (§ 10) ; ajoutés par K4 (`1.2`, #163), les
deux actions du décalage de vitesse, l'état `rate_offset`, ses quatre événements (§ 4.5) et les
quatre motifs de la tenue (§ 5) ; ajoutés par #201 (`1.3`), le nom du type de monture
(`mount.status.mount_type_name`) et l'état `mount_type`, ce qui est vérifié sur ce type (§ 3.1) ;
depuis `1.3`, H3 n'est jamais `broken`. **Les §§ 4.6 et 4.7 sont écrits avant leur code** (#328,
le point 3) : `mount.sync`, ses champs, ses événements et ses motifs, et `mount.goto_target` et les
siens, entreront chacun dans **la mineure qui le code** (§ 10.7). Ce qu'ils ajoutent ailleurs dans ce
contrat le dit (« depuis la mineure qui code le sync », « depuis la mineure qui code le goto de
centrage »). **L'opération de la mise en service** (§ 4.9) est écrite avant son code (#354) : un
ajout, dont le § 4.9 dit la place.
*Remplace « La version du protocole est `2.0` (`cyclops_messages::PROTOCOL`, #310) : `1.3` sans le
réglage » : la lecture de la mise en service est codée, en `2.1` (#363). Et « amèneront le protocole
en `2.1` ; `mount.goto_target` et les siens, en `2.2` — les deux mineures qui suivent `2.0`, que
#328, écrit sous `1.3`, numérotait `1.4` et `1.5`. […] (« depuis `2.1` », « depuis `2.2` »). **La
lecture et l'opération de la mise en service** (§ 4.9) sont écrites avant leur code (#354) : des
ajouts, donc des mineures » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*
*Remplace « **La version du protocole** est `2.1` (`cyclops_messages::PROTOCOL`, #363) : `2.0` et la
lecture de la mise en service » : la configuration de la carte est codée, en `2.2` (#370).*
*Remplace « **La version du protocole** est `2.3` (`cyclops_messages::PROTOCOL`, #395) : `2.2` et
l'annulation de l'ouverture qui reste due » : les bornes des clients sont codées, en `2.4` (#394).*

## 1. La socket

- **Une socket Unix locale, en flux**, à `/run/cyclops/liaison.sock` (paramètre `--socket`). Le
  fichier d'un lancement précédent est remplacé au démarrage. Qui peut s'y connecter se règle par les
  droits du fichier : l'image produit les fixera, avec un utilisateur par processus (point 7).
- **Un message par ligne** : un objet JSON, UTF-8, terminé par `\n`, au plus 1 Mio ; son champ `type`
  dit ce qu'il est. Une ligne plus longue est sautée en entier, et refusée (`bad_request`).
- **Rien n'y attend.** La liaison sert sa socket depuis sa boucle principale, entre deux tranches
  d'attente sur le fil (au plus `service`, 5 ms) : elle accepte, lit ce qui est arrivé, écrit ce que
  chaque socket prend. Un client ne la bloque jamais (§ 3.3).

## 2. La connexion

**Au plus `max_clients` clients connectés à la fois** (16, `--max-clients` ; § 3.3 pour ce que
chacun peut occuper) : une connexion de plus reçoit, au lieu du `hello`, un `goodbye` de motif
`over_limit` (§ 5) qui dit le plafond, et se ferme ; c'est dit aux autres par `client_refused`
(§ 3.2), au plus une fois par seconde avec le compte, et compté dans l'état (`socket.refused`,
§ 3.1). La place d'un client parti se reprend [test
`a_connection_beyond_the_ceiling_is_closed_and_said`]. Un passage de la boucle accepte **au plus
4 connexions** ; les autres attendent dans la file d'écoute du noyau, pas dans la boucle [test
`a_pass_accepts_no_more_than_its_bound_and_none_beyond_the_ceiling`] [test
`endless_connections_to_the_socket_hold_neither_the_loop_nor_the_others`].

1. **La liaison parle la première** : un `hello` avec `protocol` (`2.4`), `peer` (`liaison`),
   `software` (sa version), `instance` (l'instant de son démarrage : son identité pour ce lancement)
   et `actions`, les opérations qu'elle accepte avec la façon dont chacune est jugée (§ 4) [test
   `the_liaison_says_hello_first_and_refuses_another_major_version`].
2. **Le client répond par son `hello`**, avec sa version. Une autre version majeure reçoit un
   `goodbye` de motif `incompatible_version`, et la connexion se ferme — un client `1.x` compris
   [test `a_client_of_protocol_1_is_closed_at_its_hello`] ; une autre mineure parle (même test que
   ci-dessus). Avant son `hello`, toute demande d'un client est refusée (`bad_request`) [test
   `every_request_has_its_response_an_unknown_action_is_refused_by_name`].
3. **Il s'abonne** s'il veut : `{"type":"subscribe","states":true,"events":true,"since":n}`. Un
   second abonnement remplace le premier. `since` est facultatif (§ 9).
4. **Il demande des opérations** : `{"type":"request","id":7,"action":"mount.check","args":null}`.
   **Chaque requête a sa réponse**, une seule :
   `{"type":"response","id":7,"outcome":{"accepted":{"result":…}},"waited_ns":…,"ran_ns":…}` ou
   `{"type":"response","id":7,"outcome":{"refused":{"reason":"mount_mute","detail":"…"}}}`. Une ligne
   qui n'est pas un message, ou un message qu'un client n'envoie pas (un `state`, un `event`…), reçoit
   une réponse refusée sans `id` (`bad_request`).
5. **Ce qu'un passage lit d'un client est borné** : au plus 16 Kio lus et **64 lignes traitées** par
   client et par passage — donc au plus 64 requêtes d'un client par passage ; le reste attend, dans
   les 4 Kio lus d'avance du client puis dans le noyau, le passage suivant, sans rien perdre [test
   `a_pass_reads_and_handles_no_more_than_its_bounds`]. 64 est le double de la file des opérations
   (32, § 4.3) : un client remplit la file en un passage, et ce qui la dépasse est refusé
   (`queue_full`) aussitôt. Un client qui écrit sans fin ne retient pas la boucle [test
   `endless_writes_of_a_client_hold_neither_the_loop_nor_the_others`]. Un client fermé — parti, son
   `goodbye` dit, ou fermé pour sa file (§ 3.3) — n'est plus lu.

*Remplace, au point 1, « `protocol` (`2.0`) » : la version que le `hello` dit, restée à `2.0` depuis
#310 ; c'est celle de `PROTOCOL` (#394).*

## 3. Ce qu'elle publie

### 3.1 L'état, en dernière valeur

Un `state` toutes les **250 ms** (`--publish-ms`), **même sans changement** : c'est le signe de vie de
la liaison pour ses abonnés ; un silence de plusieurs périodes veut dire qu'elle est morte ou figée
(architecture, « Les frontières »). `seq` croît de un par publication ; `body` est l'état
(`cyclops_messages::liaison::LiaisonState`) :

| Champ | Ce qu'il dit | Source |
|---|---|---|
| `software`, `line` | la version de la liaison ; le transport du fil (`serial /dev/ttyAMA0 57600`…) | — |
| `session` | `searching` (pas encore identifiée depuis le démarrage, avec ses tentatives), `identified` (depuis), `mute` (perdue après avoir été ouverte : la monture muette depuis…, avec ses tentatives), `unexpected_version` (produit et version lus) | CT D5, H1 ; étude E9 § 5.2 |
| `hypotheses` | H1, H3, H4, H5, H6 : `unknown`, `holds`, ou `broken` avec ce qui a été lu. **H3, le type de monture lu et publié, n'est jamais `broken`** : `unknown` tant qu'aucun `:GXAS#` n'est lu, puis `holds`, quel que soit le type (depuis `1.3`, #201) | CT § 1 |
| `versions` | `:GVP#` et `:GVN#` lus à la dernière ouverture | CT § 4.1 |
| `mount` | le dernier `:GXAS#` valide, **décodé en entier** (`status`, champ par champ du CT § 5.3), son numéro de lecture `reading`, sa date `read_at_ns` et **son âge** `age_ns` à la publication ; le type de monture (`mount_type`, octet 1 bits 4-6) avec son nom (`mount_type_name` : `undefined`, `german`, `fork`, `alt_az`, `alt_az_fork`, ou `code_<n>` ; depuis `1.3`) | CT § 5 |
| `mount.status.guiding` | **l'état de guidage entier** : octet 3 bits 5-7 (`state` et son nom `none`, `pulse`, `st4`, `buttons`, `axis_rate`), octet 2 bits 0-1 et 2-3 (`axis1`, `axis2` : 0 au repos, 1 avant, 2 arrière, 3 freinage), octet 2 bit 7 (`pulse`) | CT § 5.3 ; étude E10 § 5.2, A6 |
| `site`, `settings` | le lieu (`:Gtf#`, `:Ggf#`) tel que lu, la longitude positive à l'ouest comme TeenAstro l'écrit, et en degrés, la longitude positive à l'est (`longitude_east_deg`) ; la réfraction et le mode de recalage (`:GXrg#`, `:GXrt#`, `:GXEO#`), avec leur date | CT §§ 4.2 à 4.4 |
| `reboot_state` | la dernière lecture montre l'état d'une carte qui vient de redémarrer : à la maison ou parquée, suivi arrêté, cible 0/0, ni goto, ni guidage, ni spirale, ni séance | dégradation F4 |
| `board_restarted_at_ns` | quand un redémarrage de la carte a été vu pour la dernière fois (§ 3.2, `board_restarted`) | dégradation S11, S57 |
| `time` | l'heure (§ 8) | CT H7 |
| `exchanges` | les échanges, échoués, délais expirés, réponses invalides, octets inattendus, `:GXAS#` de réconciliation, échecs de suite (les échanges pollués compris : octets reçus après le `#` de la réponse, ou vidés au silence suivant ; CT D4), ouvertures, pertes de session | CT D1 à D5 ; dégradation S13 |
| `serialization` | les requêtes en attente, servies, la dernière attente, la plus longue, le total (§ 4.3) | étude E10 § 6.3, A7 |
| `clients` | les clients connectés | — |
| `socket` | **les bornes des clients** (depuis `2.4`, #394) : `max_clients`, le plafond ; `peak_clients`, le plus de clients connectés à la fois depuis le démarrage ; `refused`, les connexions refusées au-delà du plafond (§ 2) ; `closed_not_reading`, les clients fermés pour leur file (§ 3.3) | § 2, § 3.3 |
| `model` | le modèle d'alignement lu (`:GXAn#`, `:GXAr#`, `:GXAf#`) et sa date : par `mount.read_model`, et après une trame relayée qui peut le changer (§ 10) ; absent tant que rien ne l'a lu | CT § 4.17 ; CT § 0, garde « réglages » |
| `handset` | la raquette (§ 10.3) | étude E9 § 5.2 |
| `relay` | le relais : son point d'écoute, ses connexions, ses trames, leur attente ; depuis `2.4`, ses bornes (§ 10.4) | CT § 0 ; étude E10 § 6.3, A7 |
| `mount_type` | **le type de monture et ce qui est vérifié sur lui** (depuis `1.3`, #201) : `mount_type` et `name` (ceux du dernier `:GXAS#` valide), `alt_az` (3 ou 4), et `unverified`, ce qui n'est vérifié qu'en alt-az — vide en alt-az ; `rate_offset` (la sémantique des décalages de vitesse) et `opm` (les séquences d'OPM qui supposent l'alt-az : la montée de 45°, `:MA#`) sur tout autre type. **Un constat, pas un refus** : rien n'est refusé pour lui (CT H3, « Limite de vérification »). Absent tant qu'aucun `:GXAS#` n'est lu [test `deg_s14_monture_allemande_publiee_sans_refus`] | CT § 1, H3 |
| `sync` | **le sync de la monture** (§ 4.6 ; depuis la mineure qui le code) : `in_flight`, la séquence en cours, son étape, T0 et P, ou rien ; `resume`, une séquence gardée pour la réouverture, ou rien ; `last`, la dernière issue, son verdict et sa date ; `suspended`, la cause (`aa_session`, `pier_side`, `repeated_failures`) et l'échéance, ou rien ; `failures_in_a_row`, le compte des séquences ratées de suite ; `watch`, l'étape 9 en attente, ou rien ; `readings_kept`, le nombre de lectures gardées et la plus ancienne ; `mark`, `mark_error`, la marque « sync en vol » | CT § 6.2 ; dégradation §§ 3.1, 4.2 à 4.5 |
| `goto` | **le goto de centrage de la liaison** (§ 4.7 ; depuis la mineure qui le code) : `own`, l'`id`, l'instant du lancement et la cible du goto que la liaison a lancé, ou rien ; `running`, vrai tant que la dernière lecture le montre en cours | CT § 6.3 |
| `command` | **le droit de commande** (§ 4.8 ; écrit avant son code, #341) : `source` (`default` avant que la conduite ait parlé, `conduite`, `conduite_gone`), `generation` et l'`instance` de la conduite qui l'a donné, `mode`, `mount`, `rate_offset`, `user_motion`, `since_ns` ; `peers`, le rôle reconnu de chaque client connecté (ou `none`) à côté du `peer` qu'il annonce ; `roles_error`, une erreur de la table des rôles | `7_Docs/contrat-conduite.md` §§ 2.2, 7 |
| `rate_offset` | le décalage de vitesse (§ 4.5) : ρ et δ relus (octets 68 et 76), aussi en 16 chiffres hexadécimaux (au bit près), le suivi et le mode, et la lecture qui les a donnés (`readback`) ; leur **propriétaire** (`owner`), `cyclops`, `other` ou `none` ; la dernière pose de la liaison, demandée et posée (`last_pose`) ; le bail restant (`lease_ns`) ; la marque « en vol », présente ou non (`mark`), et la dernière erreur de son fichier (`mark_error`) [test `deg_s83_bail_expire_annule`] ; l'annulation de l'ouverture qui reste due (`cancel_due`, depuis `2.3`, #395 ; § 4.5), ou rien | CT § 6.4 ; étude E11 § 7.1 |
| `commissioning` | **la mise en service, lue sur la carte** (§ 4.9 ; depuis `2.1`, #363) : `done` (`true`, `false`, `"unknown"`), le nom que la conduite cite ; `impossible` (le plancher matériel tombé) ; `points`, les quatre points (`hardware`, `microsteps`, `tracking_compensation`, `gnss_time`), chacun `done`, `not_done`, `not_applicable`, `unread` ou `impossible`, avec ce qui a été lu et sa date ; `read_at_ns` et `cause` de la dernière lecture. `operation`, l'opération `mount.commission` en cours et sa dernière issue, est écrit avant son code (#354) et vient avec lui [test `mes_carte_configuree_par_un_autre_outil_lue_faite`]. `points.hardware.read` porte `driver` et `board`, où la fiche lit sa variable `driver` (`7_Docs/contrat-enregistrement.md` § 10, S3) ; `points.microsteps` tire ses exposants du même `:GXCS#` que `configuration`, à la même date (depuis `2.2`) [test `the_microsteps_point_and_the_configuration_are_one_reading`] | `7_Docs/contrat-mise-en-service.md` §§ 3.1, 4.4 |
| `configuration` | **la configuration des moteurs de la carte**, telle qu'elle tourne (depuis `2.2`, #370) : les octets 0 à 31 de `:GXCS#`, `axis1` le moteur 1 (octets 0 à 15), `axis2` le moteur 2 (16 à 31) ; par axe, sous les noms des variables de la fiche et **dans leur forme `V`** (`7_Docs/contrat-fiche.md` § 5.5) : `current` (`low_ma`, `high_ma`), `reduction` (× 1000), `steps_per_turn`, `microsteps` (l'exposant), `reversed`, `silent`, `backlash_setting` (`arcsec`, `rate`) ; `read_at_ns` et `cause` (comme `commissioning.cause`) de la lecture qui l'a donnée [test `the_configuration_is_published_by_axis_in_the_form_of_the_fiche`]. Lue aux occasions des micropas de la mise en service (§ 4.9). **Absente** (`null`) tant qu'aucune lecture n'a réussi dans la session, et dès la perte de session [test `the_configuration_is_absent_until_read_and_from_a_loss_of_the_session`] ; **une lecture qui échoue la garde**, avec la date de la dernière bien lue [test `a_reply_that_is_not_one_keeps_the_configuration_and_leaves_the_point_unread`]. Ce qui tourne, en RAM : `:SXMm`, qui n'écrit que l'EEPROM, ne s'y voit qu'après un redémarrage de la carte [test `a_relayed_frame_that_changes_the_configuration_is_said_cause_relay`] | CT § 3.1 ; `7_Docs/contrat-enregistrement.md` §§ 5, 10 (S1) |

La liaison lit `:GXAS#` toutes les **250 ms** (`--poll-ms`) quand aucune opération ne tient le fil
[test `the_liaison_opens_its_session_and_reads_the_mount`]. Depuis la mineure qui code le sync, elle
gardera ses `‹lectures gardées›` dernières lectures valides, chacune datée de l'envoi de `:GXAS#` et
de la fin de sa réception, pour juger l'encadrement d'une pose (§ 4.6).

*Ajoutés au tableau, la ligne `configuration` et, à la ligne `commissioning`, la phrase sur `driver` et
`points.microsteps` : la configuration de la carte, codée en `2.2` (#370).*

*Remplace, dans le tableau, « depuis `2.1` » (`sync`), « depuis `2.2` » (`goto`), et, pour
`commissioning`, « écrite avant son code, #354 » et « ; `operation`, l'opération `mount.commission`
en cours et sa dernière issue » : la lecture est codée en `2.1` (#363), sans son opération ; et
« Depuis `2.1`, elle garde » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

### 3.2 Les événements, numérotés

Chaque `event` porte `seq`, de 1, de un en un, pour ce lancement de la liaison, `at_ns`, `kind` et
`body`. La liaison garde les **256** derniers (`events_kept`) ; chacun est aussi écrit sur sa sortie
d'erreur, son journal. Les sortes (`cyclops_messages::liaison::event`) :

| `kind` | Quand | `body` |
|---|---|---|
| `session_opened` | l'ouverture a réussi (D5) | `versions`, `attempt` |
| `opening_failed` | une ouverture a échoué ; dit une fois tant que la cause ne change pas | `step`, `why`, `attempt` |
| `session_lost` | `‹N échecs›` échanges ratés de suite, ou le fil lui-même perdu | `failures`, `last` |
| `unexpected_version` | la carte annonce un autre produit ou une autre version (H1) ; dit une fois | `product`, `version` |
| `residue` | le `#` seul de l'ouverture a fait répondre la carte (CT § 2.6) | `reply`, `class` (F6), et ce que montrent les lectures suivantes : `slewing`, `tracking`, `alignment_phase`, `alignment_star`, `aligned`, `stars` (`:GXAn#`) |
| `board_restarted` | la session perdue, la réouverture montre l'état F4, que la dernière lecture d'avant ne montrait pas | `before` |
| `hypothesis` | une hypothèse change : rompue, ou tenue de nouveau | `hypothesis`, `check` |
| `exchange_failed` | en session, un échange a échoué (D4) | `frame`, `source` (`liaison`, `relay`, `lane`), `failure` (`timeout`, `invalid`, `line`), `detail`, `bytes` |
| `unexpected_bytes` | des octets que personne n'a demandés (D1) | `bytes`, `count` |
| `time_origin` | l'origine de l'heure change (§ 8) | `origin`, `established`, `kept` |
| `loop_froze` | la boucle de la liaison n'a pas tourné pendant plus de `freeze` (500 ms) | `gap_ns` |
| `refused` | une requête a été refusée | `action`, `id`, `reason`, `detail` |
| `orphaned` | une opération a fini après le départ de son client (§ 4.2) | `action`, `id` |
| `client_refused` | des connexions refusées au-delà du plafond de clients (§ 2) ; **au plus une fois par seconde**, pour les refus depuis la fois d'avant : une rafale de connexions n'est pas une rafale d'événements (depuis `2.4`, #394) [test `refusals_in_a_burst_make_a_bounded_number_of_events`] | `count` (les refus que l'événement dit), `clients` (connectés), `max_clients` |
| `client_closed` | un client fermé par la liaison parce qu'il ne lit même pas ce qu'il a demandé (§ 3.3) ; un par client (depuis `2.4`, #394) [test `a_client_that_does_not_read_its_refusals_is_closed_and_said`] [test `a_client_that_does_not_read_its_responses_is_closed_and_said`] | `client` (son numéro pour ce lancement), `peer` (ce que son `hello` annonçait, `null` avant lui), `reason` (`over_limit`), `detail`, `goodbye` (le `goodbye` a pu lui être écrit en entier) |
| `handset_connected`, `handset_refused`, `handset_disconnected`, `relay_stopped`, `handset_gesture`, `syncs_suspended`, `syncs_released`, `move_stop` | le relais et la ligne d'arrêt (§ 10.5) | § 10.5 |
| `rate_offset_set`, `rate_offset_cancelled`, `rate_offset_changed`, `rate_offset_found`, `rate_offset_cancel_due` (depuis `2.3`) | le décalage de vitesse (§ 4.5) | § 4.5 |
| `sync_done`, `sync_resumed`, `sync_watched` | le sync de la monture (§ 4.6 ; depuis la mineure qui le code) | § 4.6 |
| `goto_arrived` | le goto de centrage de la liaison arrivé (§ 4.7 ; depuis la mineure qui le code) | § 4.7 |
| `command_changed` | le droit de commande change : un `command.set` accepté, la conduite partie (§ 4.8 ; écrit avant son code, #341) | `before`, `after`, `cause` (`conduite`, `conduite_gone`) |
| `commissioning_read` | la mise en service : un point qui change de `status` à une lecture, hors de l'opération (§ 4.9 ; depuis `2.1`, #363) | `point`, `before`, `after`, `cause`, `done` (`7_Docs/contrat-mise-en-service.md` § 4.4) [test `mes_carte_configuree_par_un_autre_outil_lue_faite`] |
| `commissioning_started`, `commissioning_step`, `commissioning_suspended`, `commissioning_resumed`, `commissioning_ended` | la marche de l'opération de la mise en service (§ 4.9 ; écrits avant leur code, #354) | `7_Docs/contrat-mise-en-service.md` § 4.4 |
| `configuration_changed` | une lecture de `:GXCS#` change une valeur de `configuration` (§ 3.1) sur un axe, la première lecture de la session comprise (de rien à lue) ; un par axe changé ; une lecture qui ne change rien, ou qui échoue, n'en émet pas ; la perte de session est `session_lost` (depuis `2.2`, #370) | `axis` (`axis1`, `axis2`) ; `changes`, un objet : pour chaque variable changée, `before` (`null` quand la configuration n'était pas lue) et `after`, dans la forme de l'état ; `cause` (`opening`, `period`, `relay`, `request`, comme `commissioning_read`) ; `read_at_ns` [test `a_change_made_on_the_usb_port_is_said_at_the_period_and_a_reading_without_change_says_nothing`] [test `a_relayed_frame_that_changes_the_configuration_is_said_cause_relay`] |

*Remplace « depuis `2.1` » (`sync_done`…) et « depuis `2.2` » (`goto_arrived`) : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363). Et
la ligne unique des six événements de la mise en service, « écrits avant leur code, #354 » :
`commissioning_read` est codé en `2.1` (#363), les cinq de l'opération restent écrits avant leur
code.*

### 3.3 Ce qu'un abonné lent perd

**Publier n'attend jamais** (architecture, « Les frontières ») : chaque client a une file bornée,
écrite sur sa socket non bloquante (`cyclops_messages::outbox`) [test
`a_slow_subscriber_never_blocks_the_liaison`] [test
`a_subscriber_that_never_reads_never_blocks_the_publisher`] :

- **un état** pas encore commencé est remplacé par le plus récent : un abonné lent reçoit le dernier
  état, jamais un arriéré ;
- **un événement** est jeté au-delà de 64 Kio en attente : l'abonné le voit au trou dans les numéros,
  et redemande « depuis n » (§ 9) ;
- **une réponse**, un `hello`, un `gap`, un `goodbye` sont gardés jusqu'à 256 Kio ; au-delà, le client
  ne lit même pas ce qu'il a demandé : la liaison le ferme, **et le dit** (depuis `2.4`, #394) — à
  lui, un `goodbye` de motif `over_limit`, si sa socket peut encore en prendre un en entier (ce
  qu'elle prend de sa file la vide) ; aux autres, l'événement `client_closed` ; dans l'état,
  `socket.closed_not_reading` [test `a_client_that_does_not_read_its_refusals_is_closed_and_said`]
  [test `a_client_that_does_not_read_its_responses_is_closed_and_said`] [test
  `a_client_closed_for_its_outbox_is_said_and_gets_a_goodbye_when_it_can_read_it`]. Ainsi des
  refus que le serveur rend lui-même (une ligne qui n'est pas un message) comme des réponses aux
  requêtes.

Une ligne n'est jamais coupée. Les autres clients et la boucle n'en sont pas retardés.

**La mémoire qu'un client peut occuper**, au plus : sa ligne en cours d'assemblage (1 Mio, § 1), ce
qu'il a de lu d'avance (4 Kio, § 2) et sa file (256 Kio), environ **1,26 Mio** ; pour les 16 clients
du plafond (§ 2), **environ 20 Mio**, 4 % des 512 Mo du Pi Zero 2 W. Le noyau garde en plus les
tampons de chaque socket, à ses valeurs par défaut. Le relais (§ 10.4) y ajoute environ 19 Kio.
Au-delà d'une borne, **le client paie, pas la ligne** : il est fermé, la liaison ne ralentit pas
pour lui.

## 4. Ce qu'elle accepte : les opérations

### 4.1 Le mécanisme

**Le pointage demande des opérations, pas des trames** (architecture, Q1). Une opération est un nom
d'une **table extensible** (`4_Firmware/liaison/src/ops.rs`) ; la liaison l'exécute **de sa première
trame à sa dernière**, sérialisée avec tout le reste sur le fil (CT D2), puis rend son résultat ou un
refus avec son motif. Les compositions du CT § 6 y entrent comme opérations : le décalage de
vitesse (§ 4.5), le sync qui préserve la cible d'un autre client (§ 4.6) et le goto de centrage
(§ 4.7) ; les gestes d'OPM viendront avec le point 5. La liaison est le driver de la monture, le
pointage en est le cerveau.

**Ce qui borne les trames.** Une opération n'atteint le fil que par les types de trames de la
liaison (`4_Firmware/liaison/src/frame.rs`) : `Frame`, **les lectures de l'ensemble fermé** (CT
§ 3) [test `the_operations_of_142_read_the_closed_set`], et `WriteFrame`, **ses trames
d'écriture**, que la liaison construit seule, sous leur forme canonique (CT § 4), d'une valeur, jamais
d'un texte : aujourd'hui `:SXRr,<hex16>#` et `:SXRd,<hex16>#`, l'opération du décalage de vitesse
(§ 4.5) [test `deg_s71_relecture_differente_repose_une_fois`]. Aucune trame hors de l'ensemble
fermé ne peut partir par cette voie. `:SrL`, `:SdL`, `:CM#` et `:MS#` y entreront avec `mount.sync`
et `mount.goto_target` (§§ 4.6, 4.7 ; brique P3c), les trames d'OPM avec le point 5. **La garde d'intention** du CT § 8 (« jamais `:A0,r<n>#` ni `:AB#`
pour recaler ») est **une garde de la liaison**, portée par le nom de ses opérations : une opération
qui recale ne pourra pas émettre ces trames (CT § 0).

**Les opérations de #142**, toutes des lectures (celles du décalage de vitesse, les premières qui
écrivent, sont au § 4.5) :

| `action` | Trames | Résultat | Jugée sur |
|---|---|---|---|
| `mount.identify` | `:GVP#`, `:GVN#` | `Versions` : `product`, `version` | les réponses |
| `mount.read_state` | `:GXAS#` | `MountReading` : la lecture décodée, son numéro et sa date | **la relecture** : la réponse nomme la lecture qui l'a jugée (`judged_on`) |
| `mount.read_site` | `:Gtf#`, `:Ggf#` | `Site` | les réponses |
| `mount.read_settings` | `:GXrg#`, `:GXrt#`, `:GXEO#` | `Settings` | les réponses |
| `mount.check` | `:GVP#`, `:GVN#`, `:GXrg#`, `:GXrt#`, `:GXEO#`, `:Gtf#`, `:Ggf#` : les lectures de l'étape 0 de la dégradation § 4.3, que `mount.sync` joue lui-même (§ 4.6) : le pointage ne la demande pas avant un sync (CT D5) | `CheckResult` : les trois, et les hypothèses | les réponses |
| `mount.read_model` | `:GXAn#`, `:GXAr#`, `:GXAf#` | `Model` : `stars`, `rms`, `terms` | les réponses |

Aucune ne prend d'argument (`null`, ou un objet vide) ; un argument est refusé (`bad_request`). Ce
qu'elles lisent met à jour l'état publié (versions, réglages, lieu, hypothèses, dernière lecture).

**« Jugée sur la relecture »** est une forme générique : une action dont les trames ne répondent
rien, ou dont la réponse ne dit pas ce qu'elle a fait, est jugée sur un `:GXAS#` lu après elles, et
sa réponse porte `judged_on` (`reading`, `at_ns`). Le `hello` dit, pour chaque action, `reply` ou
`readback`. Les actions de la voie (1d, CT § 13.1, « Après ») et, un jour, le pulse-guide la
reprendront (étude E10 § 6.3).

### 4.2 Un client qui disparaît au milieu

Une opération commencée va **à son terme** : un client qui se ferme au milieu ne laisse jamais le fil
à moitié. Sa réponse n'a plus où aller : l'événement `orphaned` le dit [test
`a_client_gone_in_the_middle_leaves_the_line_whole`]. Les requêtes encore en file de ce client sont
exécutées de même.

### 4.3 L'attente derrière le fil

Une requête attend dans une file (au plus 32 requêtes, paramètre `queue`) que la liaison ait fini
l'opération ou la lecture en cours : **cette attente est mesurée**
et publiée, dans chaque réponse (`waited_ns`, et `ran_ns`, la durée de l'opération) et dans l'état
(`serialization`) [test `the_wait_behind_the_line_is_measured_and_published`] (étude E10 § 6.3,
A7). Une opération de sept lectures tient le fil environ 85 ms sur la fausse monture, `‹silence›`
compris. Les trames du relais passent par **la même file**, leur attente publiée de même (§ 10.4) ;
la voie (1d) y passera aussi.

**Ce qui passe avant la file.** Le travail périodique de la liaison, quand il est dû — l'ouverture,
la lecture de l'état, la ligne d'arrêt (§ 10.6), les relectures d'une hypothèse rompue, la
relecture de la mise en service (§ 4.9) — passe
avant la file : une raquette qui lit `:GXAS#` sans pause, comme la raquette portée le fait, n'en
affame aucun, et n'attend jamais plus que l'un d'eux. Hors session, une ouverture dure plus que
`‹période de reprise›` sur une ligne muette (son `‹délai max›`) : la suivante est due dès qu'elle
finit ; **une trame de la raquette passe entre deux ouvertures** [test
`deg_s55_raquette_derriere_une_monture_muette`] [test
`deg_s58_raquette_identifiee_apres_la_monture`].

### 4.4 Les refus

| Motif | Quand |
|---|---|
| `unknown_action` | le nom n'est pas dans la table : un client plus récent que la liaison ; ou une action plus récente que la version que le client a dite dans son `hello` (§ 10.7, depuis `2.1`) [test `a_client_of_2_0_does_not_know_the_reading_of_the_commissioning`] |
| `bad_request` | avant le `hello` ; une ligne qui n'est pas un message ; des arguments à une action qui n'en prend pas ; des arguments manquants, de trop, mal typés ou non finis à une action qui en prend (§ 4.5) [test `deg_s78_nan_refuse_rien_ne_part`] |
| `queue_full` | 32 requêtes attendent déjà |
| `mount_searching` | pas de session, jamais ouverte depuis le démarrage |
| `mount_mute` | pas de session : perdue, la monture muette ; ou perdue pendant l'opération |
| `mount_unexpected_version` | la carte annonce une autre version (H1) |
| `exchange_failed` | un échange de l'opération a échoué (délai expiré, réponse invalide) ; la liaison réconcilie (D4). **Une opération n'est jamais rejouée** : le client redemande |
| `out_of_range` | un décalage de vitesse au-delà de `‹borne›` (§ 4.5) ; rien ne part [test `deg_s78_nan_refuse_rien_ne_part`] |
| `hypothesis_broken` | une écriture demandée sous une hypothèse fausse, de H4 à H6 (CT § 6.1) : `mount.set_rate_offset` (§ 4.5) ; rien ne part [test `deg_s72_annulation_permise_sous_une_hypothese_rompue`]. Jamais pour le type de monture (H3) [test `deg_s14_monture_allemande_publiee_sans_refus`] ; `mount.sync` et `mount.goto_target` aussi (§§ 4.6, 4.7) |
| `no_command_right` | une opération que le droit de commande couvre, demandée par un client qui ne détient pas sa part, à l'arrivée ou à la sortie de la file ; rien ne part (§ 4.8 ; écrit avant son code, #341) |
| `not_allowed` | `command.set` d'un client qui n'est pas la conduite (§ 4.8 ; écrit avant son code) |

Les refus propres au sync et au goto de centrage — `no_solve`, `not_still`, `mount_busy`,
`push_to`, `mount_error`, `session_open`, `handset_session`, `pier_side`, `repeated_failures`,
`tracking_stopped` — sont aux §§ 4.6 et 4.7. **Pour eux, un refus veut dire que rien n'a été
écrit** : `exchange_failed` n'y suit jamais une écriture (§ 4.6, « La règle des issues »).

Hors session, une requête est refusée dès qu'elle arrive, avec le motif de la session ; pendant une
ouverture, elle attend sa fin, puis passe ou est refusée [test
`a_request_out_of_session_is_refused_with_the_sessions_reason`] [test
`deg_s03_operation_interrompue_par_une_monture_muette`].

### 4.5 Le décalage de vitesse : `mount.set_rate_offset`, `mount.cancel_rate_offset`

**Écrit avant le code (#154), tenu depuis #163 (ticket K4)** : la face socket de la séquence du CT
§ 6.4, dans la liaison (`4_Firmware/liaison/src/engine/rate.rs`, `src/rate.rs`), ses tests ceux
de la dégradation, S71 à S88 et R14 (`4_Firmware/liaison/tests/degradation.rs`). Ces deux actions,
leur état et leurs événements se sont ajoutés à la table **en version mineure** (§ 10.7) : la
version `1.2`. Depuis `2.0` (#310), tout client avec qui la liaison parle les connaît : un client
`1.x` est fermé dès son `hello`, et rien de ce qu'il demande ne part [test
`a_client_of_protocol_1_is_closed_at_its_hello`].

**Les noms** [arbitrage de l'architecte, 2026-10-17, E11-13]. Deux actions de la table, pour la
tenue continue de la cible : la boucle les demande, et elle seule — en Service ; en
Caractérisation, la caractérisation, pour ses protocoles (`7_Docs/contrat-conduite.md` § 1). La
liaison le vérifie par le droit de commande, part `rate_offset` (§ 4.8) ;
`mount.cancel_rate_offset`, un arrêt, est acceptée de tous. Elles disent « décalage de
vitesse » (*rate offset*) : jamais `offset.…`, le préfixe de l'interface pour le décalage œil–tube
(CT § 0, « Deux décalages, deux mots »).
*Remplace « le pointage les demande, et lui seul » : le décalage de vitesse appartient à la boucle
[décision 1 de l'architecte, 2026-10-23, #341].*

| `action` | Arguments | Trames (CT § 6.4) | Résultat | Jugée sur |
|---|---|---|---|---|
| `mount.set_rate_offset` | `ra_rate` : ρ, en secondes d'AD par seconde sidérale (la convention ASCOM, CT § 4.9) ; `dec_rate` : δ, en secondes d'arc par seconde sidérale (CT § 4.10) ; deux nombres JSON | `:SXRr,<ρ>#`, `:SXRd,<δ>#`, `:GXAS#` ; si `:SXRd` répond `0`, `:SXRr,0000000000000000#` avant la relecture | `RateOffset`, ci-dessous | **la relecture** (`judged_on`) |
| `mount.cancel_rate_offset` | aucun (`null`, ou un objet vide) | `:GXAS#` s'il le faut ; puis, si le décalage de vitesse relu est celui de Cyclops, `:SXRr,0000000000000000#`, `:SXRd,0000000000000000#`, `:GXAS#` | `RateOffset` | **la relecture** |

**La forme canonique est construite par la liaison seule** (CT §§ 4.9, 4.10) : les 16 chiffres
hexadécimaux du `double`, octet 0 à 0xff pour une valeur non nulle. La boucle envoie des nombres,
jamais du texte de trame (*Remplace « Le pointage envoie » : la boucle pose*). **δ = 0 exactement
est posé comme la signature** (CT § 4.10) : chaque `mount.set_rate_offset` est une pose pendant une
tenue ; seule `mount.cancel_rate_offset` pose zéro.

**Les refus, rien sur le fil** (CT § 6.4, étape 0) :
- `bad_request` : un argument manquant, de trop, mal typé, ou **non fini** — JSON n'a ni NaN ni
  infini, et un nombre que le décodage ne rend pas fini est refusé de même [arbitrage de
  l'architecte, 2026-10-17 : « refuser ce qui n'est pas fini »]. Une ligne qui écrit `NaN`, ou un
  nombre que le décodeur JSON ne représente pas (`1e400`), n'est pas un message : refusée sans `id`
  (§ 2) [test `deg_s78_nan_refuse_rien_ne_part`] ;
- `out_of_range` : |ρ| > 1 ou |δ| > 15, **`‹borne›`** (CT § 4.9), la valeur du produit ; la liaison
  n'a pas d'autre borne, et celle du banc à scène accélérée, plus large, est un paramètre de banc qui
  n'est pas celui du produit [arbitrage de l'architecte, 2026-10-17, E11-4] ;
- `hypothesis_broken` : une hypothèse de H4 à H6 rompue (CT § 6.1), pour `mount.set_rate_offset`
  seulement — **pas le type de monture** (H3), qui ne bloque rien : hors alt-az la pose part,
  `:SXRd` répond `0` sans compensation sur deux axes (dégradation S72) [test
  `deg_s72_sxrd_refuse_sur_equatoriale`], et sur deux axes elle est relue comme en alt-az [test
  `pose_sur_allemande_compensee_sur_deux_axes_relue_comme_en_alt_az`] ;
  `mount.cancel_rate_offset` reste permise, l'annulation de son propre décalage de vitesse étant
  une des exceptions du CT § 6.1 [test
  `deg_s72_annulation_permise_sous_une_hypothese_rompue`] ;
- les refus de session du § 4.4 (`mount_searching`, `mount_mute`, `mount_unexpected_version`), et
  `queue_full` ;
- pendant l'opération : `exchange_failed` (§ 4.4), la liaison réconciliant par `:GXAS#` ; le
  propriétaire publié dit alors ce que la carte tient. Le bail renouvelé et la marque écrite le
  restent : une trame a pu partir.

**Le résultat** (`RateOffset`), sur la relecture de l'opération :
- `requested` : ρ et δ demandés ; `posed` : les valeurs posées, δ canonique (la signature à la place
  de zéro) ; `sent` : faux si `mount.cancel_rate_offset` n'avait rien à annuler ;
- `ra_rate`, `dec_rate` : relus, octets 68 et 76 ; `match` : vrai si l'octet 68 vaut
  fl(1 − fl(1 − ρ)) et l'octet 76 le δ posé, au bit près (CT §§ 4.9, 4.10) ;
- `dec_reply` : la réponse de `:SXRd`, `1` ou `0` (CT § 4.10 ; dégradation, S72) ;
- `tracking` : l'octet 0 bit 0, sans lequel le décalage de vitesse est sans effet ; `mode` : l'octet 0
  bits 2-3 ;
- `owner` : le propriétaire relu (ci-dessous) ; `lease_ns` : le bail restant ; `judged_on`
  (`reading`, `at_ns`).

La liaison rend ce qu'elle relit ; **ce que la boucle fait d'une relecture qui diffère** (une
seconde pose, la suspension) est à la dégradation (S71 à S74), pas à la liaison
[test `deg_s71_relecture_differente_repose_une_fois`] [test `deg_s74_mode_relu`].
*Remplace « ce que le pointage fait d'une relecture qui diffère » [décision 1 de l'architecte,
2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7].*

**Le bail et son renouvellement** [arbitrage de l'architecte, 2026-10-17, E11-1]. Chaque
`mount.set_rate_offset` exécuté renouvelle le bail pour `‹bail décalage›` (5 s, § 6) ;
`mount.cancel_rate_offset` le clôt. **À son expiration**, la liaison annule elle-même le décalage de
vitesse s'il est relu le sien, relit, efface sa marque, et publie `rate_offset_cancelled`, cause
`lease` : une boucle figée ou morte ne laisse pas un décalage de vitesse au-delà du bail
(dégradation, S83, S84) [test `deg_s83_bail_expire_annule`] [test
`deg_s84_pointage_relance_ne_renouvelle_pas`]. Hors session, rien ne part à l'expiration : la
marque reste, et l'ouverture annule. Le bail est celui du décalage de vitesse de la carte, pas d'un
client : une boucle relancée qui ne repose rien le laisse expirer. Un renouvellement sans trame (une
action de plus, ou un champ), qui éviterait de reposer une commande inchangée, n'est pas décidé : il
attend la mesure de l'occupation du fil [carte 22] ; il s'ajouterait en version mineure.
*Remplace « un pointage figé ou mort » et « un pointage relancé » [décision 1 de l'architecte,
2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7] ; les noms des tests ne changent pas.*

**La marque « en vol »** [arbitrage de l'architecte, 2026-10-17, E11-2]. Un fichier sous
`/run/cyclops/` (son chemin, un paramètre de la liaison, comme `--time-origin`, § 8), écrit par
écriture atomique (fichier temporaire, `fsync`, renommage : Q5) **avant la première trame de chaque
`mount.set_rate_offset`**, avec les valeurs posées ; **effacé** dès qu'une relecture ne montre plus
de décalage de vitesse de Cyclops : son annulation relue, zéro relu, ou le décalage d'un autre
client. À l'ouverture, la liaison le lit : avec la marque, un décalage de vitesse relu est le sien,
et annulé, toujours — même la dernière pose de cette même liaison, son bail courant, après une
session perdue puis rouverte : la session perdue suspend la tenue, et toute suspension annule, sauf
le ciel perdu [arbitrage de l'architecte, 2026-10-17, E11-5] ; la boucle, si elle vit, repose
ensuite (*Remplace « le pointage, s'il vit, repose »*). **Ce décalage-là n'est pas gardé**
[arbitrage de l'architecte, 2026-10-18] : une coupure plus courte que le bail fait perdre au plus
une seconde environ de décalage, `‹borne›` × 1 s ≈ 15″ sur le ciel, invisible à 81× ; l'exception
coûterait une règle d'ouverture et un état gardé à travers la perte de session (dégradation, § 5.11,
« Ce qui a été arbitré ») [test `deg_s88_session_perdue_decalage_marque_annule_a_la_reouverture`]
[test `deg_s85_liaison_relancee_annule_le_decalage_marque`]. Sans la marque, à la première ouverture
d'un lancement, **la signature** de δ dit le sien (CT § 6.4, « À l'ouverture » ; dégradation, S80,
S81, S85, S86, R12) [test `deg_s86_pi_redemarre_decalage_signe_annule`]. Zéro relu avec la marque
(la carte redémarrée, S87 ; un résidu tronqué, S79) : rien à annuler, la marque effacée [test
`deg_s87_marque_effacee_carte_redemarree`] [test `deg_s79_residu_sxr_tronque`].

**L'annulation de l'ouverture qui reste due** (depuis `2.3`, #395 ; CT § 6.4, « À l'ouverture »).
Une annulation par la marque ou la signature qui finit sans zéro relu — un échange raté, la
session gardée ou non, ou une relecture non nulle — reste due, sous sa cause : la liaison la
retente, `:SXRr,0000000000000000#`, `:SXRd,0000000000000000#`, `:GXAS#`, au plus une fois par
`‹période de reprise›` depuis la fin de la précédente, sans plafond, jusqu'à zéro relu ou une pose
de Cyclops, qui la remplace sous son bail neuf. Tant qu'elle court, tout décalage non nul relu est
celui de Cyclops (`owner` `cyclops`) et la marque reste ; la liaison écrit la marque quand
l'obligation naît si elle n'y est pas (la signature), et une ouverture pendant qu'elle court annule
encore, sous la même cause. Chaque tentative réussie est un `rate_offset_cancelled` (`match` dit si
zéro est relu) ; ses échecs ne font pas d'événement, sauf le premier, `rate_offset_cancel_due`. **Un
autre client** qui pose son décalage pendant qu'elle court le voit annulé : R12 et R14 prolongés sur
sa durée (dégradation, R12, R14) [test `deg_s88_l_annulation_ratee_a_l_ouverture_est_retentee`]
[test `deg_s86_l_annulation_ratee_par_la_signature_est_retentee`] [test
`deg_s85_le_jugement_du_proprietaire_ne_defait_pas_l_obligation`] [test
`deg_s88_l_obligation_survit_a_la_perte_de_session_avec_la_marque`] [test
`deg_s86_l_obligation_survit_a_la_perte_de_session_par_la_signature`] [test
`deg_s85_l_obligation_survit_a_la_relance_de_la_liaison`] [test
`deg_s88_une_pose_met_fin_a_l_obligation`] [test
`deg_s88_les_retentatives_ont_une_cadence_pas_de_plafond`].

[I] **Une marque qu'on ne peut écrire** (le fichier, son répertoire) n'arrête pas la pose : l'erreur
est publiée (`mark_error`), et une liaison relancée reconnaît encore son δ par la signature, comme
après un redémarrage du Pi. Refuser la pose aurait demandé un motif que la table n'a pas.

**Le propriétaire** (`owner`), après chaque `:GXAS#` : `cyclops` si les octets 68 et 76 valent, au bit
près, ce que la dernière pose de la liaison a dû y laisser ; `other` s'ils valent autre chose de non
nul ; `none` s'ils sont nuls (CT § 6.4). [I] « A dû y laisser » : chaque trame de la liaison répondue
y laisse sa valeur (`:SXRd` répondu `0`, rien) ; une trame dont l'échange a échoué peut avoir été
exécutée ou non, et sa valeur comme la précédente restent possibles jusqu'à une lecture qui
tranche. Sans cela, une pose coupée par une réponse perdue ferait prendre le décalage de Cyclops pour
celui d'un autre, et ni le bail ni une annulation ne le reprendraient. Les lectures faites pendant
les trames de la liaison elle-même (une réconciliation, l'ouverture) ne jugent pas le propriétaire :
sa relecture le juge. La liaison n'annule jamais un décalage de vitesse `other`, hors R12 et R14, à
l'ouverture (dégradation, § 6) : `mount.cancel_rate_offset` répond alors sans trame, `sent` faux, et
l'expiration du bail n'envoie rien [test `deg_s76_decalage_d_un_autre_client`]. Elle ne refuse pas pour
autant une pose par-dessus : la boucle ne la demande qu'à une action de l'utilisateur
(dégradation, S76) [même test].
*Remplace « le pointage ne la demande qu'à une action de l'utilisateur » [décision 1 de
l'architecte, 2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7].*

**L'état publié** (`rate_offset`, § 3.1) porte tout cela : les valeurs relues et leur lecture, le
propriétaire, la dernière pose, le bail restant, la marque ; et, depuis `2.3`, `cancel_due`,
l'annulation de l'ouverture qui reste due, absente (`null`) sinon : `cause` (`mark`, `signature`),
`since_ns` (sa première tentative), `attempts` (les tentatives, la première comprise),
`last_attempt_ns`, `last_failure` (pourquoi la dernière a échoué : l'échange raté, ou la relecture
non nulle), `next_attempt_ns` (la suivante, au plus tôt). Elle n'est publiée qu'une fois une
tentative ratée [test `deg_s88_les_retentatives_ont_une_cadence_pas_de_plafond`].

**Les événements** (§ 3.2), d'après l'étude E11 § 7.1 :

| `kind` | Quand | `body` |
|---|---|---|
| `rate_offset_set` | une pose exécutée quand le propriétaire relu avant n'était pas `cyclops` : le début d'une tenue, sa reprise. Les poses suivantes, une par seconde environ, ne sont pas des événements : leur résultat est dans la réponse et dans l'état [I : à une par seconde, elles chasseraient en quatre minutes les 256 événements gardés] | `id`, `requested`, `posed`, `readback`, `owner` [test `deg_s71_relecture_differente_repose_une_fois`] ; une seule pour deux poses de suite [test `deg_s83_bail_expire_annule`] |
| `rate_offset_cancelled` | une annulation relue | `cause` : `request`, `lease` (le bail expiré), `mark` ou `signature` (à l'ouverture), `command` (la part `rate_offset` du droit de commande changée de rôle, § 4.8 ; écrit avant son code, #341) ; `id` (pour `request`) ; `before`, la lecture sur laquelle l'annulation a été décidée [I : sans elle, rien ne dirait ce qui a été annulé à l'ouverture, R12, R14] ; `readback` ; `match`, la relecture à zéro [test `deg_s85_liaison_relancee_annule_le_decalage_marque`] |
| `rate_offset_changed` | un décalage de vitesse de Cyclops relu effacé ou remplacé hors de ses propres annulations : le propriétaire passé de `cyclops` à `other` ou `none`, à une lecture de la boucle, après une trame relayée, ou à l'ouverture (zéro relu, S87) ; la relecture d'une pose n'en est pas une : sa réponse le dit | `owner`, `readback`, et la trame relayée qui l'a fait, s'il y en a une (`handset_gesture`) [test `deg_s76_decalage_d_un_autre_client`] [test `the_change_of_the_rate_offset_names_the_relayed_frame`] |
| `rate_offset_found` | à l'ouverture, un décalage de vitesse non nul sans marque ni signature, qui n'est pas celui de Cyclops : celui d'un autre client, laissé | `readback` [test `deg_s86_pi_redemarre_decalage_d_un_autre_laisse`] |
| `rate_offset_cancel_due` | une annulation de l'ouverture, par la marque ou la signature, finie sans zéro relu : elle reste due, et la liaison la retente à sa cadence ; dit une fois, quand l'obligation naît ; ses tentatives suivantes se lisent dans `rate_offset.cancel_due`, et sa fin dans `rate_offset_cancelled` (`match` vrai), `rate_offset_changed` (zéro relu hors de ses annulations) ou une pose (depuis `2.3`, #395) | `cause` (`mark`, `signature`) ; `before`, la lecture sur laquelle elle a été décidée ; `failure`, pourquoi elle a échoué [test `deg_s88_l_annulation_ratee_a_l_ouverture_est_retentee`] [test `deg_s86_l_annulation_ratee_par_la_signature_est_retentee`] |

Un refus est l'événement `refused` du § 3.2.

### 4.6 Le sync de la monture : `mount.sync`

**Écrit avant le code (#328)** : la face socket du sync qui préserve la cible d'un autre client
(CT § 6.2), dans la liaison, sous les arbitrages de l'architecte sur l'étude E12 (2026-10-18,
E12-1 à E12-10). Le code et ses tests viennent avec les briques P3c à P3f (dégradation § 12). Cette
action, son état et ses événements s'ajoutent à la table en version mineure : **la mineure qui la
code**, que ce ticket écrira (§ 10.7). Un client plus ancien reçoit `unknown_action`.
*Remplace « la version `2.1` » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

**Le nom** [arbitrage de l'architecte, 2026-10-18, E12-4]. « Sync », seul, est le sync de la
monture, `:CM#` : `mount.sync`, jamais `sync.…`, le préfixe de l'interface pour la sync du décalage
œil–tube, que tient le pointage (CT § 0, « Deux décalages, deux mots »). Le pointage la demande, et
lui seul.

**Ce que la liaison fait, ce que le pointage fait** (dégradation §§ 3.1, 4.3, « Qui fait quoi »).
La liaison joue la séquence entière, de la première trame à la dernière, restauration comprise, et
**toute garde qui porte sur l'état de la monture**, même celles qui durent au-delà de l'opération :
P1 à P11, l'encadrement, G3, les suspensions, le compte des échecs. Un pointage relancé ne peut pas
les oublier : elles ne sont pas à lui. Le pointage décide quand et sur quoi synchroniser, juge la
résolution (acceptée, étoiles, champ), choisit un correctif d'après un verdict, et le dit à
l'utilisateur.

**Les arguments** (un objet JSON, rien de plus, rien de moins) :

| Argument | Ce que c'est |
|---|---|
| `sequence` | **obligatoire, sans défaut** : `"initial"` (la séquence initiale, sur une demande de l'utilisateur) ou `"corrective"` (le sync correctif, dégradation § 4.5) ; `"realign"`, le recalage d'OPM, viendra avec le point 5. Les sortes ont les mêmes trames ; elles diffèrent par leurs gardes (P11 pour `corrective`), qui sont à la liaison |
| `position` | P : `ra_deg` et `dec_deg`, la position du tube dans le repère de la carte. La liaison ramène l'AD dans [0, 360) et écrit la forme canonique (CT §§ 4.5, 4.6) ; elle ne convertit rien |
| `exposure` | **la fenêtre de pose que porte la trame résolue**, telle qu'elle la porte : `clock`, `start_ns`, `end_ns`, `uncertainty_ns` (`7_Docs/contrat-camera-solveur.md` § 2.4) [arbitrage de l'architecte, 2026-10-18]. La fenêtre d'encadrement est `[start_ns − uncertainty_ns, end_ns + uncertainty_ns]` ; la liaison ne suppose pas ce que représente l'horodatage du capteur, `uncertainty_ns` le couvre |
| `motivated_by` | pour `corrective` seulement, et obligatoire pour elle : le numéro de la lecture (`reading`) qui a motivé la correction |

**Les trames** : celles de la dégradation § 4.3, étapes 0 à 8 (CT § 6.2), et rien d'autre — les
lectures de `mount.check` (étape 0) ; `:GXAS#` ; la marque « sync en vol », puis `:GXAS#` ; `:SrL`,
`:SdL` sous leur forme canonique ; `:CM#` ; `:SrL`, `:SdL` de la restauration, au plus
`‹N restaurations›` fois ; les lectures de l'étape 8. L'étape 9 n'en ajoute pas : c'est une lecture
périodique de la liaison. La séquence tient le fil environ 350 ms, la marque comprise, sous
`‹durée max séquence›` et sous les 4 000 ms de la raquette portée (CT § 0) [I : étude E12 § 3.1].

**L'encadrement, jugé par la liaison** (dégradation § 4.2) [arbitrage de l'architecte,
2026-10-18, E12-2]. La liaison garde ses `‹lectures gardées›` dernières lectures valides, datées à
l'envoi et à la fin de la réception ; elle prend pour *avant* la dernière reçue au plus tard au
début de la fenêtre, pour *après* la première envoyée au plus tôt à sa fin (au pire, la lecture de
l'étape 1), et juge P10 sur toutes les lectures de *avant* à l'étape 3, sans décalage de vitesse non
nul. L'écart entre la lecture la plus proche et la fenêtre, ≈ 600 ms au pire, est un fait, et son
résidu est dit (dégradation § 4.2) : aucun paramètre ne le borne.

**G3, jugé par la liaison** (dégradation G3) [arbitrage de l'architecte, 2026-10-18, E12-3].
L'âge de la résolution est celui du contrat caméra/solveur § 2.4, `maintenant − (end_ns −
uncertainty_ns)`, sur `CLOCK_BOOTTIME`. La liaison le compare à `‹âge max›` à la sortie de la file
(trop vieille : refus `no_solve`, sans trame), juste avant d'écrire `:CM#` (trop vieille :
l'abandon, la cible restaurée) et au retour de cette écriture (trop vieille : le verdict « douteux »,
cause `stale`).

**La règle des issues** [arbitrage de l'architecte, 2026-10-18, E12-4] :
- **refusée ⇔ rien n'a été écrit**, que des lectures aient eu lieu ou non ;
- **acceptée ⇔ au moins une trame d'écriture est partie** : le résultat dit alors ce qui a été fait
  et ce qui a été défait.

C'est la règle de l'opération du décalage de vitesse pour ses refus sans trame. Elle s'en écarte
après une écriture, exprès : là où `mount.set_rate_offset` rend `exchange_failed` (§ 4.5), une
écriture du sync faite doit être défaite. Un échange raté en cours de séquence mène donc à D4, au
classement par E, à la restauration, et le résultat accepté le dit.

**Les refus**

| Motif | Quand | Trames |
|---|---|---|
| `bad_request` | un argument manquant, de trop, mal typé, non fini ; `sequence` inconnue ; `motivated_by` absent pour `corrective`, ou présent pour `initial` ; `end_ns` avant `start_ns`, `uncertainty_ns` négatif ; `end_ns` dans le futur de la liaison | aucune |
| `out_of_range` | une Dec hors de [−90, 90] | aucune |
| `mount_searching`, `mount_mute`, `mount_unexpected_version`, `queue_full` | § 4.4 | aucune |
| `hypothesis_broken` | une hypothèse de H4 à H6 rompue à la dernière lecture (CT § 6.1), ou à l'étape 0 ; jamais le type de monture (H3) | aucune, ou les lectures de l'étape 0 |
| `no_solve` | l'âge dépasse déjà `‹âge max›` à la sortie de la file (G3) ; pour `corrective`, une fenêtre d'encadrement qui ne commence pas après la réception de la lecture `motivated_by` [I : l'étude ne nomme pas ce refus ; c'est une résolution qui ne sert pas, pas une requête mal formée] | aucune |
| `handset_session` | les syncs suspendus par une séance `:AA#` relayée (CT § 0, garde « séance `:AA#` ») | aucune |
| `pier_side` (depuis la mineure qui code le sync) | les syncs suspendus depuis un côté de pilier consommé (dégradation S28) | aucune |
| `repeated_failures` (depuis la mineure qui code le sync) | les syncs suspendus pendant `‹pause›`, après `‹N séquences›` ratées de suite (dégradation S05) | aucune |
| `mount_busy` | P1 à P4 relus faux : un parc, un goto, un guidage, une spirale | des lectures |
| `push_to` | P5, le push-to relu | des lectures |
| `mount_error` (depuis la mineure qui code le sync) | P7, une erreur relue (octet 4 ≠ 0) | des lectures |
| `session_open` | P8, une séance d'alignement visible | des lectures |
| `not_still` (depuis la mineure qui code le sync) | P10 : la pose non encadrée (aucune lecture *avant*, une fenêtre pas encore close à l'étape 1, une horloge qui n'est pas `boottime`), des positions qui ne s'accordent pas, le suivi changé, un saut d'horloge (R-horloge) ou un décalage de vitesse non nul dans la fenêtre — avant toute écriture, la relecture qui suit la marque comprise | des lectures |
| `tracking_stopped` | P11, pour `corrective` : le suivi relu arrêté | des lectures |

*Remplace « (depuis `2.1`) » aux lignes `pier_side`, `repeated_failures`, `mount_error`,
`not_still` : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

Chaque refus après des lectures porte `judged_on`, la lecture qui l'a décidé, et son `detail` dit
laquelle des préconditions est tombée.

**Le résultat** (accepté), sur les relectures de la séquence :

| Champ | Ce qu'il dit |
|---|---|
| `sequence`, `position` | ce qui a été demandé ; P posée, sous sa forme canonique |
| `t0` | la cible relue à l'étape 1 |
| `bracket` | les lectures *avant* et *après* : leurs numéros, leurs instants d'envoi et de réception |
| `outcome` | `abandoned` (aucun `:CM#` écrit), ou le verdict : `absorbed_by_aa` (5a), `pier_side_consumed` (5b), `synced_on_other_target` (5c), `target_replaced_after` (5d), `unknown_other_target` (5e), `done` (5f), `doubtful` (5g), `refused_by_board` (5h), `unknown` (5i). Les lettres de la dégradation sont dans les contrats, pas sur le fil |
| `abandoned` | pour `abandoned` : l'étape, et pourquoi (une cible à un autre client, des préconditions perdues, R-durée, R-horloge, R-fraîcheur, un échange raté, l'âge) |
| `doubtful` | pour 5g, ses causes : `model_changed`, `clock_jump`, `stale` (R-fraîcheur, ou l'âge au retour de `:CM#`), `closing` (l'étape 8) |
| `cm_reply` | `N/A#`, rien, ou une réponse invalide |
| `target` | la cible à la dernière relecture, et sa classe : `t0`, `cyclops` (P ou E), `other` |
| `restoration` | `not_needed`, `restored` (avec le nombre de tours, au plus `‹N restaurations›`), `left_to_other` (une cible d'un autre client, laissée), `failed` |
| `closing` | l'étape 8 : ce qui a changé depuis l'étape 0 (réfraction, recalage, lieu), et si une hypothèse est maintenant rompue |
| `tracking_started` | le suivi relu arrêté à l'étape 3 et actif à l'étape 5 : le sync l'a démarré, la grâce de la carte est ouverte (dégradation F8) |
| `watch_at_ns` | l'échéance de l'étape 9 |
| `age_ns` | l'âge de la résolution au retour de l'écriture de `:CM#` (G3) |
| `judged_on` | la lecture de l'étape 5, ou la dernière de l'abandon |

La liaison rend ce qu'elle relit, le verdict compris ; elle ne rend pas « un correctif est voulu ».
La dégradation (§ 4.5) dit quels verdicts le demandent, et c'est au pointage de le lire, comme c'est
à la boucle de lire la relecture du décalage de vitesse (§ 4.5). 5i n'en est pas un.
*Remplace « comme pour le décalage de vitesse », qui le donnait aussi au pointage [décision 1,
#341 ; `7_Docs/contrat-conduite.md` § 12, E7].*

**Ce qui dure au-delà de l'opération**, à la liaison (dégradation §§ 3.1, 4.4) :
- **les suspensions** : après un 5a, les syncs suspendus, cause `aa_session` ; après un 5b, cause
  `pier_side`, jusqu'au retour de l'octet 0 bit 7 à sa valeur d'avant le sync, ou à une ouverture ;
  après `‹N séquences›` ratées de suite, cause `repeated_failures`, pendant `‹pause›`. Le compte se
  remet à zéro sur une séquence faite (5d, 5f), ou à une ouverture ; un pointage relancé ne le
  remet pas à zéro ;
- **l'étape 9** : la surveillance est la première lecture périodique après `watch_at_ns`, publiée
  (`sync_watched`) ; le pointage n'a rien à redemander ;
- **la reprise après une session perdue en pleine séquence**, en mémoire : le client reçoit tout de
  suite `mount_mute`, détail « reprise à la réouverture » ; à la réouverture, la liaison restaure T0
  si la cible est encore à elle et la carte n'a pas redémarré, puis publie `sync_resumed`. La
  séquence compte comme ratée ;
- **la marque « sync en vol »** : un fichier sous `/run/cyclops/`, écrit par écriture atomique
  (fichier temporaire, `fsync`, renommage : Q5) entre l'étape 1 et une relecture `:GXAS#`, avec
  T0, P et le texte des trames ; effacé à la fin de l'étape 7 ou de l'abandon. Une liaison relancée
  qui la trouve à son ouverture joue la même reprise, `sync_resumed`, cause `mark`, et l'efface. Ce
  n'est pas la marque « en vol » du décalage de vitesse (§ 4.5), ni la marque de séance d'OPM. Une
  marque qu'on ne peut écrire est publiée (`mark_error`) ; ce qu'elle fait alors de la séquence est
  à la brique P3f.

**L'état publié** : le champ `sync` (§ 3.1).

**Les événements** (§ 3.2). Un sync est rare, quelques-uns par minute au plus [I] : chaque issue est
un événement, sans chasser les autres des 256 gardés, au contraire des poses du décalage de
vitesse (§ 4.5).

| `kind` | Quand | `body` |
|---|---|---|
| `sync_done` | chaque issue acceptée de `mount.sync` | `id`, le résultat entier |
| `sync_resumed` | une séquence reprise à la réouverture, ou à l'ouverture d'une liaison relancée, avec la marque | `t0`, `p`, `cm_written`, la cible relue et sa classe, `restoration`, `cause` (`session` ou `mark`) |
| `sync_watched` | l'étape 9, à la première lecture après `watch_at_ns` | `id`, la lecture : l'erreur (octet 4), le suivi |
| `syncs_suspended`, `syncs_released` | existants (§ 10.5), avec depuis la mineure qui code le sync les causes `pier_side` pour un 5b de Cyclops, `aa_session` pour un 5a, et `repeated_failures` | existants |

*Remplace « avec depuis `2.1` les causes » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

Un refus est l'événement `refused` (§ 3.2).

### 4.7 Le goto de centrage : `mount.goto_target`

**Écrit avant le code (#328)** : la face socket du goto de centrage (CT § 6.3), dans la liaison. Le
code et ses tests viennent avec la brique P3g (dégradation § 12). **La mineure qui le code**, que
cette brique écrira (§ 10.7).
*Remplace « **La version `2.2`** » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

**Où il va** [H, 2026-10-18 ; arbitrage de l'architecte, E12-13]. Toujours à la cible de la tenue,
la dernière intention de l'utilisateur (CT § 6.3) : la cible de la carte s'il n'a pas recadré depuis
son goto, sinon la cible recadrée, que le pointage tient et donne.

**Les arguments** : aucun (`null`, ou un objet vide) pour un goto vers la cible de la carte ; ou
`target`, `ra_deg` et `dec_deg` dans le repère de la carte, pour un goto vers une cible recadrée :
la liaison pose alors C, lance `:MS#` et restaure T0 (CT § 6.3, « Après un recadrage »).

**Les trames** (CT § 6.3) :
- sans `target` : `:GXAS#` frais, de moins de `‹fraîcheur›` au retour de l'écriture de `:MS#` ;
  `:MS#` ; `:GXAS#` ;
- avec `target` : `:GXAS#` ; `:SrL`, `:SdL` avec C ; `:GXAS#` ; `:MS#` ; `:GXAS#` ; `:SrL`, `:SdL`
  avec T0, au plus `‹N restaurations›` fois ; `:GXAS#`.

**L'opération n'attend pas l'arrivée** [arbitrage de l'architecte, 2026-10-18, E12-12] : elle lance,
relit, et rend.

**Les refus**, rien d'écrit : `bad_request` (un argument de trop, mal typé, non fini) ;
`out_of_range` (une Dec de `target` hors de [−90, 90]) ; ceux de session et `queue_full` ;
`hypothesis_broken` ; et, sur la lecture de l'étape 1 : `mount_busy` (un goto, attente comprise, un
guidage, un parc, **une spirale** : CT §§ 4.8, 6.3), `push_to`, `mount_error` (octet 4 ≠ 0). La
liaison ne refuse rien faute d'heure : le refus `no_time_site` est au pointage (§ 8).

**Le résultat** (accepté : une trame d'écriture est partie) :
- `reply` : le caractère de `:MS#`, et son nom d'après la table du CT § 4.8 : `accepted` ;
  `below_min_altitude`, `above_max_altitude`, `axis_limits`, `motors_off` ; `goto_running`,
  `guiding_busy`, `parked` ; `error_altitude`, `error_axis1`, `error_axis2`. Un caractère hors de
  la table est une réponse invalide (CT § 4.8), et suit D4 ; pas de réponse, de même ;
- `launched` : le goto relu en cours, ou fini et la position à la cible (CT § 4.8, « Relecture ») ;
- `target` : la cible vers laquelle le goto part — la cible relue, octets 52 à 67, sans `target` ;
  C, relue avant `:MS#`, avec ;
- avec `target` : `t0`, la cible de la carte relue à l'étape 1, et `restoration`, comme au § 4.6 ;
  si C n'a pas été relue à Cyclops, `outcome` `abandoned`, et `:MS#` n'est pas parti ;
- `judged_on`.

**Ce que la liaison fait ensuite.** Elle suit **son** goto à ses lectures périodiques, sans trame de
plus, et le publie dans l'état (`goto`, § 3.1). À la première lecture qui montre l'octet 0 bit 1 et
l'octet 100 bits 5-7 revenus à 0, elle émet **`goto_arrived`**. Elle ne juge pas l'arrivée :
`‹tolérance centrage›` (sans valeur arbitrée, dégradation § 3.2), `‹écart reprise›` et `‹durée max
d'un goto›` sont au pointage (dégradation S66, S67). Elle n'envoie jamais `:Q#`. Un goto relu
interrompu (un `:Q#` de la raquette) est déjà publié par le relais (`handset_gesture`, `goto_stop`,
§ 10.5). À la réouverture, ou dans une liaison relancée, `goto.own` est perdu : un goto lancé va à
son terme sans Cyclops, il n'y a rien à défaire.

**La garde du déplacement sans fin** [arbitrage de l'architecte, 2026-10-18, E12-10]. Un `:MS#` sans
réponse ou à réponse invalide, suivi d'un `:GXAS#` qui montre le guidage « boutons » (3), sans que ni
le relais ni la voie ne tiennent un déplacement : un `:MS#` changé en route en `:Me#`, `:Mw#`, `:Mn#`
ou `:Ms#` (CT § 4.8 ; dégradation R15). La liaison l'arrête aussitôt par sa ligne d'arrêt (§ 10.6),
et le dit : `move_stop`, cause `orphan_after_goto` (depuis la mineure qui code le goto de centrage).
*Remplace « (depuis `2.2`) » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

**Les événements** :

| `kind` | Quand | `body` |
|---|---|---|
| `goto_arrived` | la première lecture qui montre le goto de la liaison fini | `id`, la durée, la position relue, l'écart à la cible du goto en secondes d'arc |
| `move_stop` | existant (§ 10.5), avec depuis la mineure qui code le goto de centrage la cause `orphan_after_goto` | existant |

*Remplace « avec depuis `2.2` la cause » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

Le lancement est dans la réponse : un événement de plus ne dirait rien de plus. Un refus est
l'événement `refused`.

### 4.8 Le droit de commande

**Écrit avant son code (#341)** : la face liaison du droit de commande que donne la conduite,
`7_Docs/contrat-conduite.md` (« la conduite »), qui en porte la source (`plans/machine-etats.md`,
règle 2 : « un seul module commande la monture […]. La liaison refuse les mouvements des autres ») et
la table, mode par mode (son § 1). **La liaison applique le droit ; elle ne tient pas le mode** : la
sécurité au plus près du moteur, l'intention de l'utilisateur hors du fil (`machine-etats.md` § 6).

**Qui le donne : la conduite seule.** Par l'action `command.set` (la conduite, § 7) : `generation`,
`mode` (publié, journalisé, jamais décisif), `mount` et `rate_offset` (un rôle, `liaison` pour
`mount`, ou `null`), `user_motion` (`pass`, `mode_busy` ou `push_to`). Elle n'est acceptée que d'un
client reconnu au rôle `conduite` ; d'un autre, refusée `not_allowed`, et rien ne change. Un rôle
inconnu, un motif hors de ces deux, une `generation` qui ne croît pas pour la même instance de la
conduite : `bad_request`. Acceptée, elle répond la génération appliquée, et le droit vaut pour la
requête suivante.

**Comment la liaison reconnaît le détenteur** [décision 3 de l'architecte, 2026-10-23, #341 : « le
droit ne se déclare pas, il se reconnaît »]. Pas au `peer` de son `hello`, un nom que le client
annonce (§ 2), mais à **l'utilisateur de son processus** : l'uid que le noyau attache à la connexion
(`SO_PEERCRED`, lu à l'acceptation), qu'un client non privilégié ne peut pas choisir, et que la table
des rôles du déploiement (#334) nomme. Le mécanisme, ses cas (un client sans rôle, un uid nommé deux
fois) et ses tests sont à la conduite, § 2.2 ; ce paragraphe ne touche pas aux droits du fichier de la
socket (§ 1).

**Ce qu'il couvre**, en trois parts :

| Part | Ce qu'elle couvre |
|---|---|
| `mount` | `mount.sync` (§ 4.6) et `mount.goto_target` (§ 4.7) ; les mouvements des protocoles de caractérisation et les gestes d'OPM, quand ils entreront dans la table ; à `liaison`, la mise en service de la liaison elle-même, `mount.commission` (§ 4.9), que ce droit commence et dont le retrait l'arrête entre deux étapes, ce qui est écrit restant écrit (la conduite, § 11 ; `7_Docs/contrat-mise-en-service.md` § 4.6) |
| `rate_offset` | `mount.set_rate_offset` (§ 4.5) |
| `user_motion` | les trames du relais (§ 10) et de la voie (1d) qui bougent le tube, classées par leur effet (la conduite, § 5.1) [décision 2, #341] ; **les trames qui commencent le push-to** (`:EMS#`, `:EMA#`, `:EMU#`), qui rendent le tube à la main de l'utilisateur et déduisent leur règle de cette part : refusées quand elle vaut `mode_busy`, bail de centrage compris, rien sur le fil ; passées quand elle vaut `pass` ou `push_to` — en Push-to, choisir un objet de plus est le geste courant (la conduite, § 5.1, ligne 6a) [A 2026-10-24, E9 de la conduite, § 12] |

**Ce qu'il ne couvre jamais** :
- les lectures, toutes les opérations de #142 (§ 4.1) ;
- **l'arrêt, toujours accepté**, de tous, dans tous les modes : `mount.cancel_rate_offset`, les
  `:Q<d>#` et `:Q#` du relais, le `move` `stop` de la voie, la ligne d'arrêt (§ 10.6) ;
- **la fin du push-to, toujours acceptée** comme l'arrêt, parce que c'est ce qui défait : `:EMQ#`
  du relais ; et **`mount.end_push_to`** (écrit avant son code ; la conduite, § 12, E10), que la
  conduite demande à l'abandon de Push-to (sa ligne 6) : la liaison envoie `:EMQ#`, lit sa réponse
  `1`, puis `:GXAS#`, et rend l'octet 5 bit 2 relu (`push_to`) ; aucune part du droit n'est
  requise. Ce que `:EMQ#` fait des moteurs avec 0001 est à venir avec 0001 au CT ;
- les trames du relais et de la voie qui ne bougent pas le tube, qui passent dans tous les modes sous
  les gardes du relais (§ 10.2) — `:ECS#` et `:ED#` de la page push-to de la raquette en sont ;
- ce qui défait ce qu'un rôle a fait sous son droit, accepté de ce rôle une fois le droit retiré (la
  conduite, § 4.3) : chaque opération de ce genre le dira à son entrée dans la table.

*Remplace, ligne `mount`, « à `liaison`, la mise en service de la liaison elle-même, que ce droit
commence et dont le retrait l'arrête entre deux étapes (la conduite, § 11) » : son opération est
écrite (#354), et son abandon ne réécrit rien [A 2026-10-24, `plans/machine-etats.md` § 9].*

*Remplace, ligne `user_motion`, « classées par leur effet (la conduite, § 5.1) [décision 2, #341] »
seul, et ajoute la fin du push-to aux exceptions : E9 est tranché, le push-to suit la carte [A
2026-10-24, `plans/machine-etats.md` § 9] ; les trames qui commencent le push-to étaient comptées
parmi celles qui ne bougent pas le tube.*

**Ce qu'elle répond aux autres : un refus, et rien sur le fil.**
- Une opération couverte, demandée par un client qui ne détient pas sa part : refusée
  `no_command_right` (§ 4.4) dès son arrivée, et de nouveau **à sa sortie de la file**, si le droit a
  changé pendant qu'elle attendait ; `detail` nomme le détenteur de la part. Aucune trame ne part. Une
  opération commencée, elle, va à son terme (§ 4.2) : le droit se juge avant la première trame.
- Une trame du relais refusée n'est pas envoyée ; la raquette reçoit la réponse de refus de la
  conduite, § 5.1, et la liaison le dit (`relay_stopped`, `why` : le motif de `user_motion`). La voie
  refusera de même son `move` `start` (1d).

**Quand la part `rate_offset` change de rôle**, ou tombe à personne, et que la dernière lecture montre
un décalage de vitesse de Cyclops (`owner` `cyclops`, § 4.5), la liaison l'annule elle-même, comme à
l'expiration du bail : `rate_offset_cancelled`, cause `command`. Hors session, rien ne part, la
marque reste, et l'ouverture annule (§ 4.5). [I : un module qui a perdu le droit ne doit pas laisser
son décalage jusqu'à `‹bail décalage›` ; l'Initialisation, en particulier, l'exige nul (dégradation
S98).]

**Avant la conduite, et sans elle** (la conduite, § 8). Au démarrage de la liaison, le droit est
celui de Repos (`source` `default`) : personne ne commande ; le relais et la voie passent comme en
Repos ; tout ce que le droit couvre est refusé, sauf l'arrêt et ce qui défait (la conduite, § 4.3).
Quand la connexion de la conduite qui a donné le droit se ferme, la liaison revient aussitôt au
droit de Repos (`command_changed`, cause `conduite_gone`) ; une conduite figée garde le droit
qu'elle a donné jusqu'à ce que le superviseur la tue. Une liaison relancée ne garde aucun droit.
**Sans conduite, aucun module de Cyclops ne commande la monture** : la pose d'un décalage de
vitesse, qu'aujourd'hui tout client obtient — la liaison admet une requête sur son nom et la
version que le client a dite (§ 10.7), ses arguments, la session et la place dans la file, jamais
sur le rôle du client (`4_Firmware/liaison/src/engine.rs:599-650`), et les gardes de `mount.set_rate_offset` sont ses
arguments, la session et H4 à H6 (`4_Firmware/liaison/src/engine/rate.rs:164-191`) —, demandera la
part `rate_offset` ; les suites du § 4.5 la prendront d'un faux de la conduite.
*Remplace « refusé, sauf l'arrêt » : la forme de la conduite, § 8.4, « sauf l'arrêt et ce qui
défait » ; et « (`4_Firmware/liaison/src/ops.rs:6-10`) », des lignes qui décrivent la table des
opérations en général, par celles qui prouvent l'absence de garde sur le client (constat du
qualifier de #341).*
*Remplace « sur son nom, ses arguments, la session et la place dans la file, jamais sur le client
(`4_Firmware/liaison/src/engine.rs:579-616`) » : la version du `hello` y est revenue avec `2.1`, et
les lignes ont bougé (#363).*

**Ce qu'elle publie** : l'état `command` (§ 3.1), l'événement `command_changed` (§ 3.2) ; un refus est
l'événement `refused`.

**La version.** Un refus nouveau pour une action qui n'en avait pas (`mount.set_rate_offset`, d'un
client sans le droit) change son sens : c'est une version **majeure** (§ 10.7) — la majeure qui suit
la version du code quand le droit y entre (`3.0`, que le sync et le goto de centrage l'aient précédé
chacun dans sa mineure de `2.x` ou non).
*Remplace « l'aient précédé en `2.1` et `2.2` ou non » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).* `command.set`, l'état `command`, l'événement `command_changed`,
l'opération `mount.end_push_to` et les motifs `no_command_right` et `not_allowed` y entrent avec
elle.

Le code et ses tests viennent avec la conduite, contre un faux d'elle : un refus sans trame, le
droit jugé à la sortie de la file, l'arrêt dans tous les modes, une trame du relais refusée, une
trame qui commence le push-to refusée sous `mode_busy` et passée sous `push_to`, `:EMQ#` dans tous
les modes, la conduite partie, le décalage annulé au changement de son détenteur, `command.set` d'un
autre client.

### 4.9 La mise en service : l'état `commissioning`, `mount.read_commissioning`, `mount.commission`

**La lecture est codée (#363, version `2.1`) ; l'opération est écrite avant son code (#354)** : la
face socket de `7_Docs/contrat-mise-en-service.md` (« la mise en service »), qui en porte les
sources, les trames, les valeurs, les refus et les tests. Ce paragraphe n'en dit que ce que voit un
client de la socket. Les tests de la lecture sont dans `4_Firmware/liaison/tests/commissioning.rs`.
*Remplace « **Écrit avant son code (#354)** » : la lecture est codée (#363).*

**La lecture** sert dès l'étape 3 de l'ordre (la première session de banc) ; l'opération, à l'étape 4
[A 2026-10-24, `plans/machine-etats.md` § 9, E4].
- **L'état `commissioning`** (§ 3.1) dit les quatre points de la mise en service — le plancher
  matériel, les micropas à 1/256, en équatoriale le suivi compensé sur les deux axes, sur une 240 ou
  260 portant le patch 0006 l'heure au GNSS — et en tire `done` : vrai quand tous les points qui
  s'appliquent sont faits, **lus sur la carte, quel que soit l'outil qui les a écrits** (la mise en
  service, §§ 3.1, 3.2). C'est ce que la conduite recopie (la conduite, § 3.1).
- **Quand elle lit** : à l'ouverture de session, à chaque `:GXAS#` (le suivi compensé), dans
  l'opération et à sa fin, après une trame relayée qui peut changer un point, toutes les
  `‹relecture mise en service›`, et sur demande (la mise en service, § 3.3). Un point qui change
  hors de l'opération est l'événement `commissioning_read` [test
  `mes_carte_configuree_par_un_autre_outil_lue_faite`] [test `mes_trame_relayee_relit_les_micropas`].
- **Ce qu'elle lit des micropas**, elle le lit dans `:GXCS#`, la configuration des moteurs, qu'elle
  publie aussi : l'état `configuration` (§ 3.1) et l'événement `configuration_changed` (§ 3.2),
  depuis `2.2` (#370). Une lecture, aux mêmes occasions, à la même date ; ni `:GXMMR#` ni `:GXMMD#`
  ne partent.
- **Ce qu'elle coûte** : 25,2 ms de ligne à l'ouverture, 22,0 ms à chaque relecture (la mise en
  service, § 3.4) [test `mes_cout_sur_le_fil_a_l_ouverture_et_a_chaque_relecture`].
  *Remplace « 6,3 ms de ligne à l'ouverture, 3,1 ms à chaque relecture » : `:GXCS#` (#370).*

| `action` | Trames | Résultat | Jugée sur |
|---|---|---|---|
| `mount.read_commissioning` | `:GVb#`, `:GVB#`, `:GXCS#` ; `:GXTP#` quand le patch 0006 sera au CT ; le dernier `:GXAS#` | `commissioning`, sans `operation` ; l'état `configuration` mis à jour avec lui (depuis `2.2`) [test `mes_lecture_sur_demande_de_tout_client`] | les réponses |
| `mount.commission` | ses étapes (la mise en service, § 4.3) : `:SXMMR,8#`, `:SXMMD,8#`, `:T2#`, `:SXTP,1#`, chacune seulement si son point n'est pas fait, et leurs relectures | `commissioning.operation.last` (§ 3.1) | **la relecture** |

*Remplace, à la ligne `mount.read_commissioning`, « `:GVb#`, `:GVB#`, `:GXMMR#`, `:GXMMD#` » et
« `commissioning`, sans `operation` » : les micropas se lisent dans `:GXCS#`, qui donne aussi
l'état `configuration` (#370 ; la mise en service, § 9, É4).*

- **`mount.read_commissioning`** est une lecture : le droit ne la couvre pas (§ 4.8) ; sans argument,
  comme celles de #142 (§ 4.1). Elle met l'état à jour, `cause` `request`. Tant que le droit n'est
  pas codé, tout client la demande ; il ne la couvrira pas.
- **`mount.commission`** n'est demandée par aucun client : **la liaison la joue elle-même** quand un
  `command.set` fait passer la part `mount` à `liaison`, ce que la conduite ne fait qu'en Mise en
  service (§ 4.8) ; demandée sur la socket, elle est refusée `no_command_right`, `detail` `liaison`,
  et rien ne part. Elle s'arrête entre deux étapes quand le droit lui est retiré, et **ce qui est
  écrit le reste** ; elle attend, suspendue, hors session ou sous une hypothèse rompue ; elle finit en
  échec sur un plancher tombé, une monture en mouvement, une séance ouverte, un refus que seule la
  configuration figée des micropas explique, une relecture qui diffère (la mise en service, §§ 4.2 à
  4.6). Ses écritures sont durables : jamais en Service, jamais sous la part `rate_offset` (la mise en
  service, § 5).
- **Ses écritures n'entrent pas encore dans `WriteFrame`** (§ 4.1) : elles ne sont pas dans le jeu
  fermé du CT, et y entreront avant que l'opération se code (la mise en service, § 9, É2).

**La version** (§ 10.7). Tout est un ajout, donc une **mineure** :
- **la lecture** — l'état `commissioning` sans `operation`, `mount.read_commissioning`,
  `commissioning_read`, `‹relecture mise en service›` — est entrée en **`2.1`** (#363), la mineure qui
  suivait `2.0`. `mount.read_commissioning` est la première opération ajoutée en mineure de `2.x` :
  elle a réintroduit le `since` des opérations ; un client `2.0` qui la demande reçoit
  `unknown_action`, et rien ne part [test `a_client_of_2_0_does_not_know_the_reading_of_the_commissioning`] ;
- **la configuration de la carte** — l'état `configuration`, l'événement `configuration_changed`,
  lus avec les micropas — est entrée en **`2.2`** (#370), la mineure qui suivait `2.1` : deux
  ajouts ; la lecture des micropas par `:GXCS#` ne change ni un nom ni un sens de `2.1` ;
- **l'opération** — `mount.commission`, `commissioning.operation`, les cinq autres événements et les
  motifs `hardware_unsupported`, `microsteps_fixed`, `readback_differs` (§ 5) — ne se commence que
  par `command.set`, qui entre avec la majeure du droit (`3.0`, § 4.8) : elle entre dans `3.0`, ou
  dans une mineure de `3.x` qui la suit.

*Remplace « entre dans la mineure qui suit la version du code quand elle y entre, à l'étape 3. Si
`mount.read_commissioning` est la première opération ajoutée en mineure de `2.x`, elle réintroduit
le `since` des opérations, avec son test » : codée en `2.1`, la première (#363).*

## 5. Les motifs

**La table des motifs est unique** : `cyclops_messages::Reason` (`4_Firmware/messages/src/reason.rs`),
que la crate commune porte pour tous les processus, avec le texte du HAT et la phrase du panneau ;
l'étude E9 § 5.4 y renvoie. Un motif nouveau se propose dans le contrat qui l'emploie, et s'ajoute à
cette table, jamais à côté, par le ticket qui le code. Un client qui lit un motif que sa version ne
connaît pas lit `unknown`.
*Remplace « celle de l'étude E9 § 5.4, que la crate commune porte désormais », et, dans les
paragraphes qui suivent, chaque « à reporter […] par l'architecte » : E9 § 5.4 n'est plus une
table, il renvoie à la crate [A 2026-10-24 ; `etudes/E9-interface.md` § 5.4, dans l'atelier].*

Ce que #142 y ajoute : de l'étude E9 § 5.3, `wrong_step`, `out_of_range`, `handset_not_ready`,
qu'emploient ses actions sans que son § 5.4 les liste ; de l'étude E10 (§ 5.3, A9),
`external_guiding` ; de la liaison, `unknown_action`, `incompatible_version`, `bad_request`,
`exchange_failed`, `queue_full`.

**Ajoutés par K4** (#163) à la table unique (`4_Firmware/messages/src/reason.rs`), pour la tenue
[arbitrage de l'architecte, 2026-10-17, E11-12, « avec celui de SG08 »] ; ce sont des motifs de la
phase `suspended` que publie le pointage (dégradation, § 3.1), et la table est unique pour tous les
processus. La liaison ne les publie pas, sauf `tracking_stopped` depuis la mineure qui code le sync
(ci-dessous) : le pointage les emploiera (K7) :

| Motif | Ce qu'il dit | Situations |
|---|---|---|
| `tracking_stopped` | « suivi arrêté » : la tenue suspendue tant que le suivi relu est arrêté ; depuis la mineure qui code le sync, aussi le sync correctif refusé (P11, ci-dessous) | dégradation S73 ; S54 |
| `tracking_rate_changed` | « vitesse de suivi changée » : un autre client, ou la raquette, a effacé ou remplacé le décalage de vitesse de Cyclops ; la tenue attend une action de l'utilisateur | dégradation S71, S75, S76 |
| `holding_impossible` | « tenue impossible » : la tenue diverge malgré la calibration et le grand écart, ou une commande hors bornes a été demandée | dégradation S78, S100 |
| `dec_not_compensated` | « Dec non compensée » : `:SXRd` répond `0`, la carte ne compense que l'AD | dégradation S72 |

*Remplace « sauf `tracking_stopped` depuis `2.1` » et, dans le tableau, « depuis `2.1`, aussi le
sync correctif refusé » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

Leur texte du HAT et leur phrase du panneau sont dans la table, avec eux. `out_of_range` et
`hypothesis_broken`, que l'opération du décalage de vitesse emploie aussi, y étaient déjà.

**Ajoutés par `mount.sync`** (§ 4.6, depuis la mineure qui le code) à la table unique [arbitrage de
l'architecte, 2026-10-18, E12-5]. *Remplace « (§ 4.6, depuis `2.1`) » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).* Écrits avant le code : la brique P3c les met dans
`4_Firmware/messages/src/reason.rs`, avec leur texte du HAT et leur phrase. La liaison les rend
elle-même, aux refus de `mount.sync` et de `mount.goto_target` ; la table étant unique, le pointage
les emploie aussi pour dire pourquoi il ne synchronise pas :

| Motif | Texte du HAT (proposé, étude E12 § 4.4) | Ce qu'il dit | Situations |
|---|---|---|---|
| `mount_error` | « Monture / en erreur » | la carte signale une erreur (limite d'axe, hauteur) : pas de sync ni de goto de centrage tant qu'elle tient (P7) | dégradation S36, P7 ; CT § 6.3, étape 1 |
| `not_still` | « Monture / a bougé » | la monture a bougé depuis la pose, ou la pose n'est pas encadrée, ou l'horloge de la carte a sauté (P10, R-horloge) | dégradation S17, S21, S23, S24, S25, S26 |
| `pier_side` | « Côté / de pilier » | un sync a consommé la demande de côté d'un autre client : les syncs suspendus jusqu'au retour du côté | dégradation S28 ; R4 (b) |
| `repeated_failures` | « Échecs / répétés » | `‹N séquences›` ratées de suite : les syncs suspendus pendant `‹pause›` | dégradation S05, S13, S37 |

**`tracking_stopped` sert aussi au sync.** La liaison le rend au refus de P11, pour un sync correctif
(§ 4.6) ; sa phrase du panneau, qui ne parlait que de la tenue, se généralise : « le suivi est
arrêté : ni tenue, ni correctif, jusqu'à ce qu'il reprenne » (P3c la change dans la table).
`mount_busy`, `push_to`, `hypothesis_broken`, `session_open`, `handset_session` et `no_solve`
(« pas de résolution valide récente » : G3) servent tels quels.

**Ajouté par les bornes des clients** (#394, depuis `2.4`) à la table unique : `over_limit`, « Client /
hors bornes » au HAT ; sa phrase : « Le client a passé une borne du processus (trop de clients
connectés, ou il ne lit pas ce qu'il a demandé) : le processus le ferme. » La liaison le donne au
`goodbye` d'une connexion au-delà du plafond (§ 2) et d'un client fermé pour sa file (§ 3.3), le
`detail` disant laquelle des deux bornes ; aucun motif existant ne disait l'une ou l'autre.

**Ajoutés par le droit de commande** (§ 4.8 ; écrits avant leur code, #341) : `no_command_right`
et `not_allowed`, avec `mode_busy` que la liaison rend pour `user_motion` ; leur texte du HAT et leur
phrase sont proposés au contrat de la conduite (§ 9), qui en ajoute d'autres pour elle-même.

**Ajoutés par la mise en service** (§ 4.9 ; écrits avant leur code, #354) : `hardware_unsupported`
(le plancher matériel tombé), `microsteps_fixed` (un refus des micropas que seule leur configuration
figée explique), `readback_differs` (une écriture acceptée que la relecture ne montre pas) ; leur
texte du HAT et leur phrase sont proposés au contrat de la mise en service (§ 6).

## 6. Les cadences et les délais

Tous sont des paramètres (`4_Firmware/liaison/src/config.rs`, et les options du programme) ; ceux
du fil sont ceux de l'UART (dégradation § 3.2), pas des lois de la liaison (architecture, dernier
paragraphe).

| Paramètre | Valeur | Ce qu'il règle |
|---|---|---|
| `‹silence›` | 10 ms | D1 |
| `‹délai(c)›` | 30 ms ; 80 ms pour `:GXAS#` | D3 |
| `‹délai max›` | 2 s | D5, étape 1 |
| `‹N échecs›` | 3 | la perte de session |
| `‹période de reprise›` | 1 s | les ouvertures ; la relecture d'une hypothèse rompue |
| lecture de l'état | 250 ms | `:GXAS#` quand le fil est libre |
| publication | 250 ms | l'état |
| signe de vie | 1 s (`--heartbeat-ms`) | § 7 |
| tranche de service | 5 ms | la plus longue attente sans servir la socket |
| gel | 500 ms | `loop_froze` |
| `‹délai freinage›` | 2 s (`--brake-ms`) | la ligne d'arrêt (§ 10.6) ; la relecture d'un relâché (§ 10.5) |
| `‹N arrêts›` | 2 (`--stops`) | les `:Q<d>#` d'un même arrêt avant le `:Q#` (§ 10.6) |
| relais | `127.0.0.1:4031` (`--relay`) | le point d'écoute de la raquette (§ 10.1) ; 8 trames dans la file de la liaison au plus, d'où qu'elles viennent (`relay_pending`, § 10.2) |
| plafond de clients | 16 (`--max-clients`) | les clients de la socket connectés à la fois (§ 2) |
| bornes d'un passage | 4 connexions acceptées, à la socket et au relais ; par client de la socket, 16 Kio lus et 64 lignes ; au relais, 8 Kio lus | ce qu'un passage de la boucle fait pour ses clients (§§ 2, 10.1, 10.2) ; des constantes de la liaison (`server.rs`, `relay.rs`), pas des options |
| file sortante du relais | 16 Kio ; tampon d'envoi demandé au noyau, 4 Kio | les réponses qui attendent la raquette (§ 10.4) |
| refus dits | une fois par seconde au plus | `client_refused`, `handset_refused` (§§ 3.2, 10.5) |

*Remplace, à la ligne `relais`, « 8 trames lues d'avance au plus » : la borne compte les trames de la
file de la liaison, d'où qu'elles viennent, et non plus celles lues depuis la connexion en cours, qui
repartaient de zéro à chaque connexion (#394).*
| `‹borne›` | \|ρ\| ≤ 1 ; \|δ\| ≤ 15″ par seconde sidérale | le refus `out_of_range` (§ 4.5) ; la valeur du produit, arbitrée (CT § 4.9), pas un réglage : une constante de la liaison (`frame.rs`), pas une option |
| `‹bail décalage›` | 5 s (`--lease-ms`) | l'expiration du bail du décalage de vitesse (§ 4.5) ; [carte 22] |
| `‹fraîcheur›` | 150 ms (`--freshness-ms`) | l'âge maximal de la lecture sur laquelle une annulation juge le propriétaire (CT § 6.4, « Annuler », étape 1 ; dégradation § 3.2) |
| marque « en vol » | `/run/cyclops/liaison-rate-offset.json` (`--rate-offset-mark`, `--no-rate-offset-mark`) | la marque du décalage de vitesse (§ 4.5) ; son chemin, un paramètre comme `--time-origin` |
| `‹relecture mise en service›` | 10 s (`--commissioning-ms`, #363) | la relecture de `:GXCS#`, les micropas et la configuration (§ 3.1), quand le fil est libre *(remplace « la relecture des micropas », #370)* : entre deux travaux, jamais au milieu d'une opération ni d'une trame relayée (§ 4.9 ; la mise en service, § 3.3) [test `mes_cout_sur_le_fil_a_l_ouverture_et_a_chaque_relecture`] |

*Remplace, à la ligne `‹relecture mise en service›`, « (écrit avant son code, #354 ; son option vient
avec lui) » : la lecture est codée, son option avec elle (#363).*

**Ceux du sync et du goto de centrage** (§§ 4.6, 4.7 ; depuis la mineure qui code chacun), écrits
avant leur code *(remplace « depuis `2.1` et `2.2` » : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363))* : leurs valeurs de départ sont celles de la dégradation § 3.2, et leurs options viennent avec
le code (briques P3d à P3g) ; ce contrat n'en nomme aucune avant lui.

| Paramètre | Valeur | Ce qu'il règle |
|---|---|---|
| `‹fraîcheur›` | 150 ms | aussi l'âge maximal, au retour de l'écriture, de la lecture sur laquelle se fonde chaque écriture du sync et du goto de centrage (dégradation § 4.3, R-fraîcheur) |
| `‹lectures gardées›` | 64 | l'historique daté des lectures, pour l'encadrement (§ 4.6) |
| `‹durée max séquence›` | 2 s | R-durée : la séquence du sync, de l'étape 0 à l'étape 8 ; sous les 4 000 ms de la raquette portée |
| `‹âge max›` | 2 s | G3 (§ 4.6) ; l'âge du contrat caméra/solveur § 2.4 |
| `‹tolérance cible›` | 1e-7° | une cible relue contre la valeur écrite, et contre E |
| `‹tolérance sync›` | 5″ | la position relue contre P à l'étape 5 |
| `‹tolérance stabilité›` | 5″ | P10 |
| `‹tolérance horloge›` | 0,5 s | R-horloge |
| `‹N restaurations›` | 2 | les tours de restauration |
| `‹surveillance›`, `‹surveillance suivi actif›` | 12 s ; 1 s | l'échéance de l'étape 9 |
| `‹N séquences›`, `‹pause›` | 3 ; 60 s | la suspension `repeated_failures` |
| marque « sync en vol » | un fichier sous `/run/cyclops/` | la reprise d'une liaison relancée (§ 4.6) ; son chemin, un paramètre comme celui de la marque « en vol » |

## 7. Le signe de vie

La liaison envoie un **`heartbeat`** au superviseur **depuis sa boucle principale**, jamais depuis un
fil à part qui vivrait encore boucle figée (architecture, Q8) : un datagramme par battement, sa ligne
JSON (`publisher`, `pid`, `seq`, `at_ns`, `period_ns`), sur la socket de datagrammes que le
superviseur lui donne (`--supervisor PATH`), à la période qu'il lui donne (`--heartbeat-ms N`, 1 s
par défaut). L'envoi n'attend pas : un superviseur absent ou lent perd des battements, comptés.
**Une boucle figée cesse de l'émettre**, et il revient avec elle [test
`the_heartbeat_stops_when_the_loop_freezes`]. Le superviseur le lit, et lui passe ces deux
arguments ; la liaison y porte le nom qu'elle annonce, `liaison` : `7_Docs/contrat-superviseur.md`.

## 8. L'heure

**Ce que la liaison publie** (`time`) : l'heure de la carte à sa dernière lecture (`board_utc`, et
en texte), son **origine** (`gnss`, `manual`, `not_established`), si elle est **établie**
(`established`), si l'origine a été **gardée à travers un redémarrage** de la liaison
(`kept_across_restart`), les marques d'un réglage à la main (`manual`), et l'horloge du système
(`system_clock` : `offset_ms`, son écart à l'heure de la carte à la dernière lecture, en
millisecondes ; `last_error`, la dernière erreur d'écriture **ou de retrait** du fichier de la
proposition 2, vide après une écriture ou un retrait réussis ; un fichier déjà absent n'est pas une
erreur : la première ouverture sans origine le retire, qu'il soit là ou non. Le retrait y est dit
depuis `2.3` (#395) [test `le_retrait_rate_de_l_origine_du_temps_est_dit`] [test
`sans_fichier_de_l_origine_du_temps_aucune_erreur`]).
*Remplace « la dernière erreur d'écriture du fichier de la proposition 2, vide après une écriture
réussie » : un retrait raté était muet [#395].*

**La liaison ne règle pas l'horloge du système** (#310) : elle la lit, pour la comparer à l'heure de
la carte (proposition 2) et publier l'écart [test `deg_s63_sans_fix_heure_non_etablie`]. L'horloge
du Pi n'a qu'un propriétaire, chrony ; l'heure et le lieu de la carte sont publiés, jamais propagés
au Pi, et le journal est daté sur `CLOCK_BOOTTIME` [décision de l'architecte, 2026-10-19 et
2026-10-21, qui remplace la proposition 1 en ce qu'elle propageait l'heure non établie au Pi]. Que
la liaison donne l'heure de la carte à chrony comme source est un ticket à venir.

**Les règles** (CT H7 ; propositions 1 et 2, arbitrées par l'humain le 2026-10-17 ; la décision
ci-dessus) :

- **GNSS** : une lecture faite à la maison ou parquée montre l'octet 3 bits 0, 1 et 2 à 1 — à
  l'ouverture, ou plus tard quand la carte se met d'elle-même à l'heure (le bit 2 monte) [test
  `deg_s63_fix_a_la_maison_heure_etablie`]. Hors de la maison, les drapeaux ne disent rien [test
  `deg_s63_sortie_de_la_maison_sans_fix`].
- **Non établie** sinon ; l'heure de la carte est publiée quand même, marquée comme telle [test
  `deg_s63_sans_fix_heure_non_etablie`].
- **L'écart** (`offset_ms`) est l'horloge du système moins l'heure de la carte, mesuré à chaque
  lecture. La carte donne des secondes entières (CT § 5.3) : son heure est prise au milieu de la
  seconde lue, plus le temps écoulé depuis la lecture.
- **Un redémarrage de la carte** fait relire l'heure et oublier l'origine établie : une réouverture
  qui montre l'état F4 efface les marques du réglage à la main et le fichier de la proposition 2 [test
  `deg_s57_alimentation_coupee_carte_redemarree`].
- **À travers un redémarrage de la liaison** (proposition 2) : l'origine établie est écrite dans
  `/run/cyclops/liaison-time-origin.json` (`--time-origin`), par écriture atomique (fichier
  temporaire, `fsync`, renommage : Q5), perdue quand le Pi s'éteint. À sa première ouverture, la
  liaison la reprend si l'heure de la carte et celle du système s'accordent encore à une seconde
  près, et si la carte n'est pas dans l'état F4 ; sinon l'heure n'est pas établie [test
  `deg_s63_demon_redemarre_hors_de_la_maison`]. La même règle garde l'origine à travers une perte de
  session.
- **La liaison ne refuse rien faute d'heure.** Refuser OPM, le sync, le goto de centrage ou la sync
  du décalage œil–tube tant que l'heure n'est pas établie est au pointage (points 3 et 5), qui lit
  `time`.

**Le point d'entrée de l'origine « réglée à la main »**, que le relais appelle (§ 10.2). Le relais vit dans la
liaison ; quand il voit passer une mise à l'heure ou à la date **relayée et répondue `1`**, il appelle
`Liaison::relayed_time_setting(Setting)` (`4_Firmware/liaison/src/engine.rs`) :

| Trame relayée, répondue `1` | `Setting` |
|---|---|
| `:SL…#`, `:SXT0…#` | `Time` |
| `:SC…#`, `:SXT1…#` | `Date` |
| `:SXT2…#`, `:gt#`, `:gs#` | `DateAndTime` |

Une heure **et** une date depuis le dernier démarrage de la carte établissent l'origine `manual`
(événement `time_origin`, fichier de la proposition 2) ; la nouvelle heure de la carte est lue, et
publiée, à la lecture suivante [test `entree_du_reglage_a_la_main_pour_1c`]. Ce n'est pas une action de la
socket : aucun client ne peut déclarer l'heure réglée. Le relais classe les trames selon cette
table (`4_Firmware/liaison/src/gesture.rs`, `time_setting`) [test
`deg_s63_reglage_a_la_main_relaye`].

## 9. Un client qui se reconnecte

- Il compare l'`instance` du `hello` à celle qu'il connaissait. **La même** : il s'abonne avec
  `since` = le dernier numéro d'événement reçu ; la liaison renvoie ceux d'après qu'elle garde
  encore, précédés d'un `gap` (`since`, `first_kept`) s'il en manque [test
  `a_subscriber_that_comes_back_asks_since_n`]. Un `since` **au-delà de son dernier numéro**,
  jusqu'à `u64::MAX`, reçoit ce qui est vrai : aucun événement d'avant l'abonnement, et aucun `gap`
  — rien n'est perdu après lui ; c'est l'erreur du client, pas une perte de la liaison, qui continue
  de le servir et lui envoie les événements suivants [test
  `a_since_past_the_last_number_gets_no_event_and_no_gap`]. **Une autre** : la liaison a redémarré, ses numéros
  repartent de 1 ; le client ne demande pas « depuis n », et repart de l'état courant : un processus
  qui redémarre ne rejoue pas l'histoire (architecture, Q2).
- L'état arrive dans la période de publication qui suit l'abonnement.
- **Une raquette qui se reconnecte** au relais (§ 10.1) repart de zéro : `handset.identified` faux
  jusqu'à ses cinq lectures d'identification ; la séance `:AA#` et la demande de côté, qui sont à la
  carte, restent.
- Une requête dont la réponse n'est pas arrivée avant la coupure a été exécutée en entier (§ 4.2) ;
  ses résultats sont perdus pour lui. Les opérations de #142 sont des lectures : il les redemande.
- **Une boucle qui se reconnecte** ne reprend aucun décalage de vitesse qu'elle n'a pas posé : elle
  repart de l'état courant, `rate_offset` compris, et laisse expirer le bail d'un décalage de
  vitesse qu'elle ne tient plus (§ 4.5 ; dégradation, S84) [test
  `deg_s84_pointage_relance_ne_renouvelle_pas`].
  *Remplace « Un pointage qui se reconnecte ne reprend aucun décalage de vitesse » [décision 1 de
  l'architecte, 2026-10-23, #341 ; `7_Docs/contrat-conduite.md` § 12, E7].*
- **Un pointage qui se reconnecte** : un sync qu'il a demandé avant de partir est allé à son terme
  (§ 4.2) ; il trouve dans l'état (`sync`) ce que la liaison garde : la dernière issue, la
  suspension en cours et le compte des échecs, qu'il ne peut ni oublier ni remettre à zéro (§ 4.6).

## 10. Le relais de la raquette (1c)

Le relais vit **dans** la liaison, seul écrivain du fil (architecture, « Suite donnée à la relecture
(#133) »). Ce paragraphe dit ce qu'il ajoute à la socket ; ce qu'il fait sur le fil est au CT (§ 0,
« les gardes du relais » ; § 13.2), ce qu'il fait quand les choses tournent mal à la dégradation
(§ 5.10, § 12). Code : `4_Firmware/liaison/src/relay.rs` (le point d'écoute),
`src/engine/handset.rs` (les gardes, les gestes, la ligne d'arrêt), `src/gesture.rs` (ce que la
liaison lit des trames), `src/lx200.rs` (la forme des réponses), `src/lane.rs` (les trames de la
voie qu'elle émet aujourd'hui).

### 10.1 Le point d'écoute

- **Un port TCP local**, paramètre `--relay` (`127.0.0.1:4031` par défaut), **ni 4030 ni 9999**, les
  ports des apps (architecture, m2) : la liaison refuse ces deux ports, et toute adresse qui n'est
  pas de bouclage — aucune trame d'app ne passe à la carte (CT § 0) [test
  `the_relay_is_local_and_not_on_the_apps_ports`]. Le port 0 fait choisir le système ; la liaison
  écrit sur sa sortie d'erreur où elle écoute (`relay listening at …`). Avec `--socket`, il fait la
  liaison **multi-instance** (note de mise en station EQ, § 5).
- **La raquette portée s'y connecte par `--relay HOST:PORT`, sans changement de son code** [banc
  `startup`].
- **Une connexion à la fois** [arbitrage de l'architecte, 2026-10-17] : une seconde est acceptée,
  fermée aussitôt, et dite (`handset_refused`) [test `one_connection_at_a_time`]. Une connexion
  fermée est vue avant que la suivante soit acceptée : une raquette qui redémarre ferme, puis se
  reconnecte aussitôt [test `a_connection_closed_is_seen_before_the_next_is_accepted`]. Une
  connexion acceptée est lue à partir du passage suivant.
- **Un passage accepte au plus 4 connexions** ; les autres attendent dans la file d'écoute du noyau.
  Les refusées sont dites ensemble : **un `handset_refused` au plus par seconde**, avec le compte des
  refus qu'il dit ; `relay.refused` les compte toutes (depuis `2.4`, #394) [test
  `a_pass_accepts_no_more_than_its_bound_and_says_its_refusals_together`] [test
  `refusals_in_a_burst_make_a_bounded_number_of_events`] [test
  `endless_connections_to_the_relay_hold_neither_the_loop_nor_the_others`].
- **`TCP_NODELAY`** est posé sur la connexion (#82 : une trame qui suit une trame sans réponse
  n'attend pas un acquittement retardé) ; **un échec est dit** (depuis `2.4`, #394), dans
  `handset_connected` (`nodelay_error`) et dans l'état (`relay.nodelay_failures`,
  `relay.nodelay_error`). Il n'échoue pas sur une connexion de bouclage qui vient d'être acceptée,
  et l'hôte ne sait pas le provoquer : la preuve est la lecture de `Relay::poll`
  (`4_Firmware/liaison/src/relay.rs`). Le tampon d'envoi de la connexion est demandé petit au noyau
  (4 Kio, que Linux double) : une connexion de bouclage prend sinon des mégaoctets d'une raquette qui
  ne lit pas (§ 10.4).
- Rien n'y attend : la liaison le sert depuis sa boucle, comme sa socket (§ 1).

### 10.2 Les trames

- **Assemblées comme le relais de TeenAstro et celui de #82 les lisent** : les octets avant `:` sont
  ignorés ; dans une trame, espace, CR, LF et 0x06 sont jetés ; 0x06 seul hors d'une trame est la
  commande ACK ; une trame finit à `#` [test `frames_are_assembled_as_teenastros_relay_reads_them`].
- **Entières seulement** : une trame que le client n'a pas finie meurt avec sa connexion, rien n'en
  atteint la carte [test `deg_s59_raquette_redemarre_trame_coupee`].
- **Comptées une à une** (depuis #394) : un ACK est une trame, et la liaison ne prend de la connexion
  que **les trames que sa file peut encore prendre** — au plus `relay_pending` (8) trames de la
  raquette dans la file, d'où qu'elles viennent, celles d'une connexion fermée comprises (elles
  passent encore, proposition 10) ; les octets qui suivent la dernière trame prise attendent dans les
  512 octets lus d'avance, puis dans le noyau [test `a_pass_gives_no_more_frames_than_its_room`]
  [test `a_burst_of_acks_holds_neither_the_loop_nor_the_queue`] [test
  `the_frames_of_a_connection_gone_still_count_in_the_bound`]. Un passage lit au plus 8 Kio : des
  octets hors trame, ou une trame jamais finie (gardée à 256 octets), ne retiennent pas la boucle
  [test `a_pass_reads_no_more_than_its_bound`] [test
  `bytes_outside_a_frame_then_a_frame_never_finished_hold_neither_the_loop_nor_the_others`].
- **Sous le droit de commande** (§ 4.8 ; écrit avant son code, #341) : les lectures et les trames
  qui ne bougent pas le tube passent dans tous les modes ; celles qui le bougent suivent la part
  `user_motion` du droit, mode par mode (`7_Docs/contrat-conduite.md`, §§ 5 et 5.1) ; l'arrêt passe
  toujours [décision 2 de l'architecte, 2026-10-23, #341]. Les trames qui commencent le push-to
  (`:EMS#`, `:EMA#`, `:EMU#`) déduisent leur règle de `user_motion` — refusées sous `mode_busy`,
  répondues `5` sans partir ; passées sous `pass` et `push_to` — et `:EMQ#`, qui le finit, passe
  toujours (§ 4.8) [A 2026-10-24, E9 de la conduite, § 12].
- **Dans la même file que les opérations** (CT § 0, garde « sérialisation » ; § 4.3) : une trame
  passe entre deux opérations, jamais au milieu [test
  `deg_s60_trame_raquette_attend_la_fin_de_la_sequence`], **en session ou non** (CT § 0, « Une
  hypothèse fausse ») [test `deg_s55_raquette_derriere_une_monture_muette`].
- **Sa réponse** est lue dans la forme que donne la table de TeenAstro (`getReplyType`,
  `CommandMeta.h`, portée ligne à ligne : `src/lx200.rs`) : rien, un caractère, ou jusqu'à `#` ; une
  trame que la table ne connaît pas part sans attendre de réponse [test `the_forms_are_upstreams`].
  Son délai est `‹délai(c)›`, doublé pour une lecture `:G…#` comme le font le relais de TeenAstro et
  celui de #82, `‹délai(:GXAS#)›` pour `:GXAS#`, `‹délai max›` (2 s) pour `:A<n>#` et `:AW#`
  (dégradation § 3.2) [test `the_relay_passes_whole_frames_and_their_replies`].
- **Les gardes du relais** (CT § 0) : les trames arrêtées [test
  `the_relay_stops_sb_u_and_frames_longer_than_27_bytes`] ; la réponse perdue [test
  `a_lost_reply_makes_the_next_exchange_a_gxas`] ; le redémarrage de la carte [test
  `deg_s57_reglage_relaye_redemarre_la_carte`] ; les réglages [test
  `a_relayed_setting_is_read_again_before_the_next_publication`] ; la séance `:AA#` [test
  `deg_s19_seance_aa_relayee_suspend_les_syncs`]. Une trame relayée sans réponse compte parmi les
  échecs de suite qui perdent la session (D4) [test `deg_s56_raquette_sans_reponse`].
- **La proposition 3** : `:MS#`, `:MA#`, `:MU#` ne passent qu'après un `:GXAS#` qui ne montre aucun
  goto ; sinon la raquette reçoit `5`, sans que la trame parte [test
  `deg_s61_goto_raquette_pendant_un_goto_repond_5`]. Un `:GXAS#` qui ne peut pas être lu (hors
  session, ligne muette) : la trame ne part pas, et la raquette n'a pas de réponse, comme d'une
  carte muette [I : rien d'autre ne dit qu'aucun goto ne court].
- **L'heure réglée à la main** : une trame de la table du § 8 relayée et répondue `1` est passée à
  `Liaison::relayed_time_setting` [test `deg_s63_reglage_a_la_main_relaye`].

### 10.3 L'état `handset`

L'état `handset` d'E9 § 5.2, et deux champs de l'architecte :

| Champ | Ce qu'il dit | Source |
|---|---|---|
| `connected` | une raquette est connectée au relais | [arbitrage de l'architecte, 2026-10-17] |
| `identified` | sur sa connexion, ses cinq lectures d'identification (`:GVP#`, `:GVN#`, `:GVD#`, `:GVB#`, `:GVb#`) relayées et répondues, `TeenAstro#` en tête ; faux dès qu'elle se déconnecte | E9 § 5.2 ; dégradation S58 [test `deg_s58_raquette_identifiee_apres_la_monture`] [banc `startup`] |
| `aa_session` | une séance `:AA#` relayée et acceptée est ouverte : les syncs du pointage sont suspendus (CT § 0, H8) ; elle se ferme à la relecture qui montre l'octet 99 revenu à 0 et le modèle valide après une référence prise, ou par `:AB#`, `:AC#` relayés et acceptés, ou par un redémarrage de la carte ; elle survit à un redémarrage de la raquette | E9 § 5.2 [test `deg_s19_seance_aa_relayee_suspend_les_syncs`] [test `deg_s59_raquette_redemarre_seance_aa_ouverte`] |
| `last_goto` | le dernier goto qu'elle a lancé : `gesture`, `frame`, `reply`, `sent` (faux : répondu `5` par la liaison, proposition 3), `accepted`, `at_ns`, `readback` (§ 10.5) | E9 § 5.2 [test `a_goto_of_the_handset_is_a_target_read_back`] |
| `moving` | les directions d'un déplacement à la main qu'elle a lancé et pas arrêté (`n`, `s`, `e`, `w`, une par axe) : vide, aucun déplacement | [arbitrage de l'architecte, 2026-10-17] [test `a_move_released_is_a_reframe_once_the_guiding_is_read_at_zero`] |
| `pier_side_request` | un côté de pilier demandé pour le prochain sync (`E`, `W`), invisible dans `:GXAS#` : les syncs du pointage sont suspendus jusqu'à ce qu'un sync relayé le consomme ou qu'un `:SmN#` l'annule (proposition 9) | [I : la proposition 9 demande que le pointage suspende ses syncs ; un pointage qui (re)démarre repart de l'état courant (architecture, Q2), qui doit donc le porter. **Ce champ n'est ni dans E9 ni dans les deux ajouts de l'architecte : à confirmer par l'architecte**] [test `proposition_09_a_pier_side_request_suspends_the_syncs`] |

### 10.4 L'état `relay`, et l'attente

`relay` : `listening` (l'adresse), `connections` et `refused`, `frames` (envoyées à la carte),
`stopped` (arrêtées par les gardes), `answered_by_liaison` (proposition 3), `lost_replies` (réponse
perdue), et **`wait`, l'attente d'une trame derrière le travail du fil, mesurée comme celle des
opérations** (§ 4.3 ; les champs de `serialization`) : en attente maintenant, servies, la dernière,
la plus longue, le total [test `deg_s60_trame_raquette_attend_la_fin_de_la_sequence`]. Depuis
`2.4` (#394), **ses bornes** : `queued_peak`, le plus de trames de la raquette dans la file à la fois
(jamais plus que `relay_pending`) ; `outbox_peak_bytes`, le plus d'octets de réponses en attente de la
raquette à la fois ; `closed_not_reading`, les connexions fermées parce que la raquette ne lisait pas
ses réponses ; `nodelay_failures` et `nodelay_error`, les `TCP_NODELAY` ratés et la dernière erreur
(§ 10.1).

**Les réponses qui attendent la raquette sont bornées** à 16 Kio (`OUTBOX_MAX`), seize fois la plus
longue réponse que le relais lit : une raquette attend chacune. Au-delà, elle ne lit pas ce qu'elle a
demandé — la réponse n'est pas gardée et la connexion est fermée ; la raquette, qui ne parle pas le
protocole, n'a que la fermeture ; c'est dit aux clients de la socket par `handset_disconnected`
(`cause` `not_reading`, § 10.5), et compté (`closed_not_reading`) [test
`a_handset_that_never_reads_its_replies_is_closed_and_said`] [test
`replies_not_read_beyond_the_bound_close_the_connection`]. **La mémoire du relais**, au plus : une
trame en cours (256 octets), ce qui est lu d'avance (512 octets), ses réponses en attente (16 Kio) et
8 trames dans la file (256 octets chacune), environ 19 Kio, plus le tampon d'envoi du noyau.

**La plus longue attente derrière le trafic de cette liaison** — l'ouverture, les relectures, les
opérations de lecture, la ligne d'arrêt — est mesurée sur l'hôte, en temps virtuel contre la
fausse monture [test `the_wait_of_the_handsets_frames_behind_the_liaison_is_measured`], et à la
vitesse de la carte par le binaire [banc `relay_wait_at_board_speed`] : `4_Firmware/
shc_cyclops_teenastro/README.md`, « The line: the relays, and the delays », en donne les mesures.
Sa borne est l'ouverture (D5 : le `#` seul et son `‹délai max›` de 2 s, puis ses lectures), sous les
4 000 ms de la raquette portée. **Les séquences du pointage l'allongeront** (`‹durée max séquence›`,
dégradation § 3.2) : `[carte 17]` reste ouvert.

### 10.5 Les événements du relais

| `kind` | Quand | `body` |
|---|---|---|
| `handset_connected` | une raquette se connecte | `connection` (son numéro pour ce lancement), `peer` ; depuis `2.4`, `nodelay_error` (`null`, ou pourquoi `TCP_NODELAY` n'a pas été posé, § 10.1) |
| `handset_refused` | une seconde connexion, fermée ; au plus une fois par seconde, pour les refus depuis la fois d'avant (depuis `2.4`) | `peer` (le dernier refusé), `why` ; depuis `2.4`, `count` (les refus que l'événement dit) |
| `handset_disconnected` | la connexion de la raquette se ferme | `connection`, `partial` (les octets d'une trame inachevée, qui n'atteignent pas la carte), `moving` ; depuis `2.4`, `cause` : `closed` (par la raquette, ou sa connexion a échoué), `not_reading` (fermée par la liaison : ses réponses en attente ont passé la borne, § 10.4) |
| `relay_stopped` | une trame arrêtée par les gardes, ou un goto qui ne part pas faute de lecture d'état | `frame`, `why`, `reply` (ce que la raquette a reçu à la place) |
| `handset_gesture` | **un geste classé** (CT § 13.2), après la relecture qui le suit | `gesture` (le chemin : `goto_radec`, `goto_user`, `goto_altaz`, `home`, `park`, `unpark`, `flip`, `sync_radec`, `sync_altaz`, `sync_user`, `sync`, `sync_home`, `sync_park`, `move`, `goto_stop`, `spiral`, `tracking`, `aa_session`, `alignment`, `pier_side`, `user_position`, `time_site`, `push_to`, `restart`, `settings`), `class`, `frame`, `reply`, `sent`, `accepted`, `proposition` (la règle du CT § 13.3 que sa ligne nomme), `detail`, `readback` ; pour un déplacement, `phase` (`start`, `release`), `direction` ou `directions`, et au relâché `stopped` ; pour `:Q#`, `goto_before` |
| `syncs_suspended` | les syncs du pointage sont suspendus | `cause` (`aa_session`, `pier_side` ; depuis la mineure qui code le sync, aussi pour un 5a ou un 5b du sync de Cyclops, et `repeated_failures`, § 4.6), `frame` |
| `syncs_released` | une suspension finit | `cause`, `by` (la trame relayée, `reading`, `board_restarted`), `reading` |
| `move_stop` | la ligne d'arrêt a fini (§ 10.6) | `cause` (`handset_gone`, `orphan_at_opening` ; depuis la mineure qui code le goto de centrage, `orphan_after_goto`, § 4.7), `directions`, `outcome` (`stopped`, `not_stopped`, `superseded` : la raquette a relancé un déplacement, `interrupted` : session perdue, `no_session` : la ligne ne porte rien), `frames` (ce qu'elle a envoyé), `rounds`, `stop_all` (`:Q#` envoyé), `goto_read`, `readback` |

*Remplace « depuis `2.1`, aussi pour un 5a » (`syncs_suspended`) et « depuis `2.2`,
`orphan_after_goto` » (`move_stop`) : aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*

**La classe d'un geste** (`class`), d'après le CT § 13.2 : `target` (un goto en AD/Dec ou `:MU#`
accepté : la cible relue est la cible de Cyclops), `drop` (Cyclops lâche sa cible, et le dit : goto
en hauteur-azimut, maison, parc, spirale — proposition 8 —, séance d'alignement de la raquette —
proposition 6 —, goto arrêté par `:Q#` — proposition 7), `reframe` (un déplacement relâché, le
guidage relu à 0 : pendant une tenue, la position relue devient la cible tenue), `relayed` (le tube
ne bouge pas, ou le geste a été refusé : Cyclops garde sa cible et son décalage œil–tube), `nothing` (rien
pour la cible : `:hR#`, `:MF#`, un déplacement lancé, un `:Q#` sans goto). Un goto de la raquette
pendant sa séance d'alignement n'est pas une cible (proposition 6 : `relayed`, et `detail` le dit)
[test `proposition_06_a_handset_alignment_session_lets_go_and_its_gotos_are_not_targets`].
Le push-to (`push_to`, `:EM…#`) reste `relayed` : son geste ne lâche rien par lui-même ; c'est la
relecture de l'octet 5 bit 2 (`mount.status.push_to`, § 3.1) qui met la conduite en Push-to, et le
pointage lâche alors sa cible (la conduite, § 5, ligne 7a) [A 2026-10-24, E9].

**`readback`**, ce que la relecture a établi : le numéro et la date de la lecture, le suivi, le
goto (octet 0 bit 1, octet 100 bits 5-7), le guidage (octet 3 bits 5-7), maison, parc, la cible
(octets 52 à 67), la position (AD, Déc, hauteur, azimut), l'octet 99, la phase d'alignement, le
modèle valide. **La liaison publie ; ce que le pointage en fait vient aux points 3 et 5.** Les
lectures (`:G…#`), les poses de cible (`:Sr…`, `:Sd…`, `:Sz…`, `:Sa…`), la vitesse `:R<n>#`, le
focuser ne sont pas des gestes : aucun événement [test `each_path_of_ct_13_2_has_its_gesture`].
Un relâché sans guidage relu à 0 dans `‹délai freinage›` est dit (`class` `nothing`, `stopped`
faux) : aucune position sur laquelle recadrer.

### 10.6 La ligne `move stop` de la voie, émise par la liaison

[arbitrage de l'architecte, 2026-10-17] 1c pose **la ligne `move stop`** de la voie (CT § 13.1),
émise en interne par les gardes de la liaison ; 1d exposera la voie sur la socket en la reprenant.
Ses trames sont celles de la table de la voie, construites par la liaison (`src/lane.rs`) :
`:Qn#`, `:Qs#`, `:Qe#`, `:Qw#`, `:Q#`, aucune ne répond.

- **`:Q<d>#`** de chaque direction à arrêter ; puis **le guidage relu à 0 dans `‹délai
  freinage›`** ; sinon `:Q<d>#` de nouveau, **`‹N arrêts›` envois en tout** ; puis, **si aucun goto
  n'est relu, `:Q#`** — jamais sur un goto relu (constat 27) — et une dernière relecture après
  `‹délai freinage›` ; au-delà, « déplacement non arrêté » est dit (`move_stop`, `not_stopped`), et
  rien d'autre ne part [test `the_stop_line_never_sends_q_on_a_goto_read`] [test
  `the_stop_line_ends_with_q_when_no_goto_is_read`].
- **Elle ne tient pas le fil entre ses trames** : les relectures qu'elle attend sont celles de la
  boucle (toutes les 250 ms), et les trames de la raquette passent entre elles.
- **Proposition 10** : la connexion de la raquette fermée sur un déplacement qu'elle a lancé et pas
  arrêté — après les trames entières qu'elle avait envoyées — fait arrêter cet axe [test
  `deg_s59_raquette_coupee_en_deplacement`] [banc `handset_gone_in_a_move`]. Hors session, la ligne
  ne porte rien : `no_session` est dit, et l'ouverture suivante voit le déplacement (proposition 11).
- **Proposition 11** : à toute ouverture, un guidage « boutons » (3) relu est relu une `‹période de
  reprise›` plus tard ; encore là, et ni le relais ni la voie ne tenant de déplacement, il est
  arrêté par `:Qn#`, `:Qs#`, `:Qe#` et `:Qw#`, et dit (`orphan_at_opening`) [test
  `deg_s62_deplacement_orphelin_a_l_ouverture`] ; un déplacement que le relais tient n'est pas un
  orphelin [test `proposition_11_a_move_the_relay_holds_is_not_an_orphan`].
- Une raquette qui relance un déplacement pendant la ligne d'arrêt la clôt (`superseded`) : ses
  `:Q<d>#` n'arrêteraient pas le geste de l'utilisateur.

### 10.7 Ce qui s'y ajoutera

Le protocole reste ouvert sans s'élargir (architecture, « Garder ouvert, sans élargir » ; étude
E10, A5). **La règle des versions** [décision de l'architecte, 2026-10-19, #310] :

- **un ajout** — une action, un événement, un champ, un motif — fait une version **mineure** : un
  client plus ancien de la même majeure les ignore, ou reçoit `unknown_action` ;
- **un retrait ou un changement de sens** fait une version **majeure** : un client de l'ancienne
  majeure est fermé dès son `hello` (`goodbye`, `incompatible_version`, § 2). Ainsi `2.0` (#310),
  qui retire l'événement `system_clock` et trois champs de `time.system_clock` (§ 8).

**Ce qu'est devenu le `since` des opérations** (autre que le `since` de l'abonnement, § 9, qui
reste). Jusqu'à `1.3`, chaque action de la table portait la version qui l'avait
ajoutée (`since`, `4_Firmware/liaison/src/ops.rs`), comparée à celle du `hello` du client : un client
`1.1` recevait `unknown_action` pour le décalage de vitesse. Sous `2.0`, toute action de la table
date de `2.0` ou d'avant, et tout client avec qui la liaison parle est `2.x` : le mécanisme ne
départageait plus personne et aucun test ne pouvait le prouver ; il a été **retiré** (#310).
**`mount.read_commissioning`, la première opération ajoutée en mineure de `2.x` (`2.1`, #363), l'a
réintroduit** : la liaison garde la version du `hello` de chaque client, et chaque action de la
table la version qui l'a ajoutée ; un client `2.0` qui la demande reçoit `unknown_action`, rien ne
part [test `a_client_of_2_0_does_not_know_the_reading_of_the_commissioning`].
*Remplace « il est **retiré** (#310), et la liaison ne garde plus la version du `hello` de chaque
client. **La première opération ajoutée en version mineure de `2.x` le réintroduira**, avec le test
qui le prouve » : c'est fait (#363).*

**Le numéro d'une version s'écrit quand elle se code** [décision de l'architecte, 2026-10-24, #363].
Un contrat écrit avant son code ne réserve aucun numéro : il dit **« la mineure qui le code »** (ou
« la majeure qui le code »), et c'est le ticket qui code qui écrit le numéro, au moment où il code,
dans le contrat comme dans `cyclops_messages::PROTOCOL`. Motif : un numéro réservé doit être
renuméroté chaque fois que l'ordre des tickets change — #310 a renuméroté `1.4` et `1.5` en `2.1` et
`2.2`, et la lecture de la mise en service, codée la première, a pris `2.1`, que le sync se
réservait.

- **La voie de l'utilisateur (1d)** : `move` (start, renew, stop, en reprenant la ligne d'arrêt du
  § 10.6), `rate.set` (CT § 13.1) s'ajoutent à la table des actions, jugées sur la relecture
  (§ 4.1) ; le bail de centrage du pointage (architecture, Q4) aussi. Ses trames passeront par la
  même file. Pendant ce bail, en Initialisation, un mouvement à la main passe, d'où qu'il vienne —
  le `move` de la voie comme le joystick de la raquette relayé ; les gestes qui mènent ailleurs
  restent refusés, l'arrêt passe toujours [décision de l'architecte, 2026-10-24, E1 de
  `7_Docs/contrat-conduite.md` § 12]. Le mécanisme du bail, et comment il se combine avec la part
  `user_motion` du droit (§ 4.8), viennent avec 1d.
- **Les opérations du CT § 6** (points 3 et 5), avec leurs trames d'écriture et la garde d'intention
  que porte leur nom. **Celle du décalage de vitesse (CT § 6.4) est tenue** : le § 4.5, version
  `1.2` (#163) ; s'y ajoutera peut-être un renouvellement du bail sans trame, si [carte 22] le
  demande. **Le sync qui préserve la cible et le goto de centrage (CT §§ 6.2, 6.3) sont écrits
  avant leur code** : `mount.sync`, § 4.6, et `mount.goto_target`, § 4.7, chacun dans la mineure qui
  le code (#328 ; briques P3c à P3g). `sequence: "realign"` s'ajoutera à `mount.sync` avec le point 5,
  en version mineure. Les gestes d'OPM restent à écrire.
  *Remplace « `mount.sync`, § 4.6, version `2.1`, et `mount.goto_target`, § 4.7, version `2.2` » :
  aucun numéro n'est plus réservé à ce qui n'est pas codé, le ticket qui code l'écrit (§ 10.7 ; décision de l'architecte du 2026-10-24, #363).*
- **Le pulse-guide**, plus tard : une action de la voie, jugée sur la relecture (étude E10 § 6.2) ;
  rien du mécanisme d'opérations n'est à prévoir pour elle.

## 11. Ce qui reste à mesurer

Les délais du fil, `[carte 1]` ; la durée du démarrage de la carte, `[carte 6]` ; l'attente d'une
trame de la raquette derrière une séquence de la liaison, `[carte 17]` : mesurée sur l'hôte derrière
le trafic de 1c (§ 10.4), elle s'allongera avec les séquences du pointage, et la carte la tranchera ;
`‹délai freinage›` et `‹N arrêts›`, que la vitesse de rappel en vigueur fixe sur carte (dégradation
§ 3.2). L'occupation du fil par la tenue, deux poses et une relecture par seconde environ, et son
effet sur l'attente des trames de la raquette : `[carte 22]`, qui décide aussi d'un renouvellement
du bail sans trame (§ 4.5). La charge de la boucle sur le Zero 2 W (une tranche de service toutes les 5 ms) n'est pas
mesurée [I : quelques appels système par tranche].
