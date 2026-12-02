# Contrat du superviseur

**Date** : 2026-10-21
**Dernière révision** : 2026-10-25
**Statut** : actif — contrat du processus superviseur de Cyclops (`4_Firmware/supervisor/`,
`cyclops-supervisor`) envers les processus qu'il supervise, et du chien de garde matériel qu'il
nourrit (§ 10) ; dans l'image produit, chien de garde compris
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-socket-liaison.md` (§ 6, § 7),
`7_Docs/contrat-teenastro.md` (H2), `7_Docs/degradation-sync-teenastro.md` (§ 12), `7_Docs/contrat-camera-solveur.md` (§ 0),
`4_Firmware/supervisor/README.md`,
`4_Firmware/messages/README.md`, `4_Firmware/messages/src/heartbeat.rs`,
`4_Firmware/liaison/README.md`, `4_Firmware/Cargo.toml`
**Dérivé de** : la note d'architecture de l'atelier (`plans/architecture-processus.md`, « La
supervision », Q8) et la note des anneaux (`plans/anneaux-noyau.md`, anneau 2, règles 2, 3, 6, 7
et 8), tenues hors de ce dépôt ; les arbitrages de l'architecte du 2026-10-19 (ticket #304),
marqués [A] ; dans ce dépôt, la forme du signe de vie (`4_Firmware/messages/src/heartbeat.rs`,
`Heartbeat` dans `4_Firmware/messages/src/message.rs`), le § 7 de
`7_Docs/contrat-socket-liaison.md`, les options de la liaison et du collecteur, le journal des
images (`4_Firmware/image/README.md`)

## 0. Lire ce contrat

**Qui il lie.** Le superviseur, `cyclops-supervisor`, et chaque processus de Cyclops qu'il démarre.
Il dit ce que le superviseur passe à un processus, ce qu'il attend de lui, quand il le tue, quand il
le relance, quand il le remplace, et ce qu'il en écrit. Ce qu'un processus fait quand un **voisin** manque n'est pas ici :
c'est à son propre contrat (architecture, « La supervision » : aucun processus n'exige qu'un autre
soit démarré avant lui).

**Marques.** Sans marque : tenu par le code du superviseur. **[test `nom`]** : tenu par le test `nom`
de `4_Firmware/supervisor/tests/supervisor.rs`, qui joue le binaire du superviseur sur des processus
de test que la suite construit, ou de ses tests unitaires (`src/config.rs`, `src/journal.rs`,
`src/watchdog.rs`). **[A]** : arbitrage de l'architecte, 2026-10-19 ; pour le chien de garde
(§ 10) et pour le repli (§ 7), du 2026-10-24 ; pour un signal refusé (§ 7, § 10), du 2026-10-25. **[H]** : décision de l'humain, 2026-10-24.
**[I]** : choix du producteur, avec son motif.

## 1. Ce qu'il fait

Le superviseur **démarre chaque processus** de sa configuration, tous à son premier tour, sans ordre
entre eux. Il **lit le signe de vie** de ceux qui battent, **arrête celui qui ne bat plus** (§ 4,
§ 6), **relance avec un recul borné** celui qui meurt ou qu'il a arrêté (§ 7), **remplace par son repli**,
une fois et pour de bon, celui qui ne tient pas et en déclare un (§ 7), et **journalise** chacun de
ces faits (§ 8). S'il en nomme un, il **nourrit le chien de garde matériel**, qui répond
de lui (§ 10).

## 2. Sa configuration

Un fichier, lu une fois au démarrage, **validé à la lecture** : un champ inconnu, une valeur hors de
son domaine, deux processus du même nom, une configuration qui donne elle-même à un processus l'un des
deux arguments du § 3 — chacun est refusé avec sa raison, et le superviseur ne démarre pas (statut 2)
[test `config::tests::each_mistake_is_refused_with_its_reason`]. Ce statut ne dépend pas de sa sortie
d'erreur, où la raison est écrite : fermée (dans l'image, un tube que lit `logger`, mort), il est le
même [test `the_exit_status_holds_when_standard_error_is_closed`]. Son format est au README de la
crate (« The configuration »).

Pour **chaque processus**, elle dit son nom (§ 4), son programme, ses arguments, **s'il bat** :
la période de son signe de vie, ou rien [A] ; et, s'il en a un, **son repli** (§ 7) : par leurs noms
dans la configuration, les processus arrêtés avec lui et ceux qui les remplacent [A]. Un repli est
refusé à la lecture comme le reste, avec sa raison : un nom qui n'est pas un processus de la
configuration, un processus qui se remplace lui-même (le déclarant parmi ceux qu'il démarre, un nom
à la fois arrêté et démarré), un nom deux fois dans une liste, un repli qui ne démarre rien, un
remplaçant que deux replis démarrent, qu'un repli arrête ou qui déclare lui-même un repli [test
`config::tests::each_mistake_is_refused_with_its_reason`].

Elle peut nommer **un chien de garde matériel** : son périphérique et son délai (§ 10). Sans lui, le
superviseur n'en ouvre aucun et n'en dit rien [A] — Cyclops tourne sur tout Linux, où le chien de
garde peut être à un autre (systemd) [test `a_process_that_beats_is_left_alone`].

## 3. Les deux arguments

À un processus **qui bat**, le superviseur passe, **après** les arguments de sa configuration [A] :

- **`--supervisor PATH`** : la socket de datagrammes du superviseur, où envoyer le signe de vie ;
- **`--heartbeat-ms N`** : sa période, en millisecondes, celle de la configuration.

Ce sont les options de la liaison (`7_Docs/contrat-socket-liaison.md` § 6, § 7) et du collecteur
(`4_Firmware/collector/README.md`), qui y sont conformes tels qu'ils sont [A]. Un processus qui
adopte le signe de vie prend ces deux options, et rien d'autre du superviseur.

À un processus **qui ne bat pas encore**, le superviseur ne passe rien : il ne surveille que sa mort
[A] [test `a_process_that_beats_is_left_alone`, dont le processus de test sort si ses arguments ne
sont pas ceux de son mode].

## 4. Le signe de vie, et le nom d'un processus

Le signe de vie est le **`heartbeat`** de `cyclops-messages` : un datagramme, sa ligne JSON
(`publisher`, `pid`, `seq`, `at_ns`, `period_ns`), envoyé **depuis la boucle principale** du processus
(architecture, Q8). Le superviseur le lit par `Message::parse`, sans en redéfinir la forme.

**Le nom d'un processus dans la configuration est le `publisher` qu'il annonce** [A] : `liaison` pour
la liaison, `collector` pour le collecteur. Le superviseur ne le lui passe pas : c'est au processus
de le connaître.

**Un battement est celui d'un processus** quand son `publisher` est un nom de la configuration **et**
son `pid` celui de l'enfant courant de ce nom. Les datagrammes arrivent sans adresse d'émetteur : le
`pid` est ce qui distingue l'enfant courant d'un ancien, ou d'un autre [A].

Le superviseur juge un battement **à son arrivée**, sur sa propre horloge monotone : `at_ns` et `seq`
ne servent qu'au diagnostic.

## 5. La période qui fait foi

**La période de la configuration fait foi** [A]. Un `period_ns` annoncé qui en diffère est
**journalisé une fois** par exécution du processus et **compté** à chaque battement ; le jugement
« figé » reste fondé sur la période configurée [test
`malformed_and_unknown_heartbeats_are_ignored_and_counted`].

## 6. Le processus figé

Un processus qui bat est **figé** quand il n'a envoyé aucun battement pendant **`frozen_after_periods`
périodes** configurées, comptées depuis son dernier battement, ou depuis son démarrage s'il n'a pas
encore battu. Il est vivant, mais sa boucle ne tourne plus.

**Par défaut, 3 périodes** [I]. Une seule tuerait sur le moindre retard d'un tour de boucle ; deux, sur
un battement perdu (un envoi qui n'attend pas en perd un quand la file de la socket est pleine) suivi
d'un léger retard. Trois tolèrent un battement perdu et un en retard. Pour la liaison, qui bat chaque
seconde, une boucle figée est arrêtée 3 s après son dernier battement, plus un tour du superviseur
(50 ms) au plus : c'est le « délai du superviseur » de la dégradation (S85, R13). Un processus qui a besoin de plus long au démarrage, ou
entre deux battements (un solveur pendant une résolution : `7_Docs/contrat-camera-solveur.md` § 6),
le dit par sa période, pas par ce nombre.

Un processus figé est **arrêté selon la séquence du § 7**, puis **relancé** [test
`a_frozen_process_is_killed_then_restarted`].

## 7. L'arrêt, et la relance

**La séquence d'arrêt.** SIGTERM ; puis, si le processus vit encore **`stop_grace_ms` après** (2 s par
défaut), SIGKILL [test `a_process_that_ignores_sigterm_is_killed_at_the_delay`]. Le délai n'est que
pour un processus qui aurait à finir quelque chose : ceux d'aujourd'hui n'en ont pas — la liaison
et le collecteur ne captent pas SIGTERM, ce qui doit survivre à leur mort est écrit au fil de l'eau
(`/run`, les fichiers du collecteur, dont SIGKILL ne perd rien d'écrit : `4_Firmware/collector/README.md`, « Durability »)
— et 2 s retardent d'autant la relance d'un figé qui l'ignorerait [I].

**Un processus n'est arrêté que récolté.** Un signal demandé n'est pas un processus tué : un SIGTERM
ou un SIGKILL que le noyau refuse (EPERM : sans `CAP_KILL`, sur l'enfant d'un autre utilisateur)
est **dit** — une ligne `err` qui nomme le processus, le signal et l'erreur —, **compté**, et
**renvoyé chaque seconde** tant que le processus vit ; seule la première d'une suite de refus est
journalisée, les suivantes vont au compteur (§ 8), et le signal qui passe enfin dit combien l'ont
précédé [I : une seconde, un appel système, et un refus qui cesse vu dans la seconde]. La séquence
continue pendant ce temps : à `stop_grace_ms` après le premier SIGTERM, envoyé ou refusé, c'est
SIGKILL qu'on envoie. Tant qu'il vit, le processus **n'est ni relancé, ni remplacé** [A : on paie
un processus bloqué plutôt que deux écrivains, le prix déjà écrit plus bas pour un processus bloqué
dans le noyau] [test `a_refused_signal_is_said_and_sent_again_until_it_is_taken`, test
`a_process_that_cannot_be_killed_is_neither_started_again_nor_replaced`].

**L'arrêt du superviseur.** SIGTERM (ou SIGINT, à une console) reçu : il applique la séquence à
**tous ses processus à la fois**, n'en relance aucun, et sort avec le statut 0 quand tous sont
arrêtés [test `sigterm_stops_every_process_then_the_supervisor`]. **Il ne les attend pas plus de
`stop_grace_ms` + 3 s** après le SIGTERM reçu [I : trois envois de plus d'un SIGKILL refusé, et
moins que les 10 s que l'image lui laisse (`S41cyclops`)] : qui vit encore alors — un signal refusé,
un processus bloqué dans le noyau — **a survécu**. Chaque survivant est nommé (`err` : son pid, le
dernier signal, envoyé ou refusé), laissé tel quel, et le superviseur sort avec le statut 1 **sans
désarmer le chien de garde** (§ 10) [A] [test
`the_stop_ends_with_a_survivor_said_and_the_watchdog_armed`].

**La relance, à recul borné.** Un processus qui meurt, ou que le superviseur a arrêté parce que figé,
est relancé après un délai : **`restart_first_ms`** (1 s) après la première exécution courte,
**doublé** à chaque exécution courte de suite, **`restart_max_ms`** (60 s) au plus. Une exécution
est courte si elle dure moins de **`stable_ms`** (60 s) ; une exécution qui atteint `stable_ms` remet
le compte à zéro [test `a_dead_process_is_restarted_with_backoff`]. Un **programme qui ne démarre
pas** (absent, non exécutable) compte comme une exécution courte : il est journalisé et réessayé au
même rythme borné, et n'empêche aucun autre de démarrer [test
`an_absent_program_is_journaled_and_retried_at_a_bounded_pace`].

**Le processus qui ne tient pas.** À **`unstable_after`** (5) exécutions courtes de suite, il est
**marqué** : une ligne de sévérité `err` le dit, une fois, avec le rythme auquel il sera encore
relancé — le superviseur ne renonce jamais. La marque se lève, journalisée, quand une exécution
atteint `stable_ms` [test `a_dead_process_is_restarted_with_backoff`].

**Le repli** [H : le mode de dégradation final]. Un processus peut déclarer un repli (§ 2) : ce qui
s'arrête avec lui, ce qui les remplace.

- **Ses remplaçants sont en réserve** : un processus qu'un repli démarre ne démarre pas au premier
  tour ; la première ligne du journal le dit.
- **Le déclencheur est la marque**, sans paramètre nouveau [A] : l'exécution qui fait qu'il ne tient
  pas — sa `unstable_after`-ième exécution courte de suite, un démarrage impossible compris — est sa
  dernière. Une mort seule, ou des morts suivies d'une exécution de `stable_ms`, sont la reprise
  normale de la relance, et ne le déclenchent jamais [test
  `a_death_alone_or_a_run_that_holds_does_not_set_off_the_fallback`].
- **Un seul écrivain à tout instant.** Le processus n'est plus relancé ; ceux que le repli arrête
  reçoivent la séquence d'arrêt (SIGTERM, puis SIGKILL à `stop_grace_ms`), ou, s'ils attendaient
  leur relance, ne sont plus relancés ; les remplaçants ne démarrent qu'au tour qui les voit **tous
  morts et récoltés** (`try_wait` a rendu leur statut : leur pid, leurs descripteurs, leurs
  périphériques sont libérés). Il n'existe aucun instant où un remplacé et un remplaçant vivent
  ensemble [test `the_fallback_starts_its_replacement_once_what_it_replaces_is_reaped`].
- **Pas de retour automatique** [A] : ce superviseur ne relance plus jamais ce qui a été remplacé —
  un processus qui a échoué cinq fois de suite et qu'on relancerait de lui-même ferait osciller la
  ligne entre deux écrivains. Seul un redémarrage du superviseur (la carte, ou l'humain) revient à la
  configuration du démarrage [même test, sur cinq reculs].
- **Le remplaçant est supervisé comme les autres** : relancé à recul borné s'il meurt, marqué s'il
  ne tient pas, jamais abandonné [test `the_replacement_is_supervised_like_the_others`].
- **Le repli ne touche pas les autres processus** [A] : ceux qu'il ne nomme pas perdent peut-être
  leur source, et le disent selon leur contrat.
- **Un seul pas** [I : le dernier mode de dégradation n'a pas de suivant, et chaque pas de plus
  serait un état de plus à prouver] : un remplaçant ne déclare pas de repli, n'est arrêté par aucun
  et n'est démarré que par un seul (§ 2).

Un processus que le repli arrête et qui resterait bloqué dans le noyau après SIGKILL, ou dont le noyau
refuserait les signaux, ne serait jamais récolté : ses remplaçants ne démarreraient pas. C'est le
prix d'un seul écrivain [test `a_process_that_cannot_be_killed_is_neither_started_again_nor_replaced`,
pour un signal refusé].

## 8. Le journal

**Où.** Le **journal du système** : chaque ligne est un datagramme syslog
(`<PRI>cyclops-supervisor[PID]: …`, facilité `daemon`) sur sa socket, **`/dev/log`** par défaut ;
dans les images, c'est le **syslogd de BusyBox**, qui la date et l'écrit dans `/var/log/messages`, en
mémoire et borné (`4_Firmware/image/README.md`, le journal de l'image `shc`). L'écriture n'attend jamais : une
ligne que le journal ne prend pas (absent, plein) est perdue et comptée [test
`journal::tests::a_line_is_one_syslog_datagram_and_an_absent_journal_counts_it_lost`].

**Quoi.** Au démarrage, les processus supervisés, ceux en réserve et les replis ; puis, pour chaque processus :

| Ligne | Sévérité |
|---|---|
| son démarrage : pid, numéro d'exécution, sa période et son seuil de figé, ou « no heartbeat » | `info` |
| son premier battement de chaque exécution, avec la période annoncée | `info` |
| une période annoncée autre que la configurée, une fois par exécution | `warning` |
| un démarrage impossible, sa raison, le délai avant le suivant | `err` |
| sa mort : son statut, sa durée, le délai avant la relance | `warning` |
| figé : depuis combien de temps, combien de périodes, le SIGTERM | `warning` |
| un SIGTERM ignoré : après combien, le SIGKILL ; ou un SIGTERM refusé jusque-là : combien de fois, le SIGKILL | `warning` |
| un SIGTERM ou un SIGKILL refusé : le signal, son pid, l'erreur, le rythme des envois suivants — la première d'une suite, les suivantes comptées | `err` |
| un signal enfin pris : combien de refus avant lui | `warning` |
| son arrêt : son statut, combien après le SIGTERM | `warning` (figé) ou `info` (arrêt du superviseur) |
| ne tient pas ; tient de nouveau | `err` ; `info` |
| ne tient pas et son repli part : lui, ceux qu'on arrête, ceux qu'on démarre — une ligne | `err` |
| arrêté par le repli d'un autre : son SIGTERM, ou « not started again » s'il attendait | `warning` |
| le repli : tous morts et récoltés, les remplaçants démarrés | `warning` |

et, pour le superviseur : le SIGTERM reçu et la séquence lancée, puis « every process stopped » ;
ou, à la borne de l'arrêt (§ 7), chaque survivant — son pid, le dernier signal, envoyé ou refusé —, puis
combien ont survécu, chacun en `err`.
Pour le chien de garde, s'il est configuré (§ 10) :

| Ligne | Sévérité |
|---|---|
| armé, au démarrage : son périphérique, son délai, relu au pilote ou non vérifié | `info` |
| ne peut être armé : la raison ; le superviseur ne démarre pas | `err` |
| une écriture qui échoue, la première d'une suite ; nourri de nouveau | `err` |
| désarmé, après « every process stopped » ; ou le désarmement qui échoue | `info` ; `err` |
| laissé armé : un processus a survécu à l'arrêt | `err` |

**Le débit est borné.** Les lignes d'un processus suivent ses démarrages, que le recul espace :
une par `restart_max_ms` au plus, en régime. Les **datagrammes ignorés** (§ 9) ne font chacun
qu'**une ligne, la première de leur sorte** ; ensuite, ils sont comptés, et les compteurs — mal
formés, inconnus, périodes annoncées autrement, signaux refusés, lignes du journal perdues — sont journalisés **toutes
les `report_ms`** (60 s) **s'ils ont changé**, et seulement alors.

La sortie standard et la sortie d'erreur des processus sont celles du superviseur, héritées : où
elles vont est à l'image qui le lance.

## 9. Ce qui est ignoré

Un **datagramme mal formé** — pas une ligne JSON, pas un message de la crate, un message qui n'est
pas un `heartbeat`, 1 024 octets ou plus — et le **battement d'un inconnu** — un `publisher` absent
de la configuration, ou un `pid` qui n'est pas celui de l'enfant courant de ce `publisher` [A] — sont
**ignorés et comptés** (§ 8). Ils ne tuent personne, et ne tiennent pas en vie un processus figé : le
battement d'un autre `pid` au nom d'un processus ne compte pas pour lui [test
`malformed_and_unknown_heartbeats_are_ignored_and_counted`]. Le battement tardif de l'enfant qu'on
est en train d'arrêter n'est pas un inconnu : il est ignoré sans être compté.

## 10. Ses bornes

- **La mémoire** est celle de la configuration : un emplacement par processus, un tampon de réception
  de 1 024 octets, des compteurs fixes. Rien ne croît avec sa durée de vie. Un battement n'alloue que
  ce qu'alloue `Message::parse` [A] ; un démarrage, ce qu'alloue le démarrage d'un processus [A] ; une
  ligne du journal, son texte.
- **Sa boucle ne bloque jamais.** Un seul fil. À chaque tour, il prend 64 datagrammes au plus (un
  flot n'affame pas le reste), regarde chaque processus sans attendre (`try_wait`), envoie ses
  signaux et ses lignes sans attendre. Entre deux tours, il attend un datagramme ou un signal,
  **50 ms au plus** : c'est la résolution de chaque délai de ce contrat.
- **Le chien de garde matériel** (`src/watchdog.rs`), si la configuration en nomme un :
  - **nourri par le tour de boucle, et par rien d'autre** — ni fil, ni minuteur —, comme le signe de
    vie d'un processus l'est par sa boucle (Q8) : un octet qui n'est pas `V`, une écriture par
    tour, qui n'attend pas [I : chaque tour, la période la plus simple ; un appel système de plus
    par tour] [test `the_watchdog_is_fed_by_the_turn_and_by_nothing_else`, test
    `a_frozen_supervisor_no_longer_feeds_the_watchdog_and_sigterm_disarms_it`] ;
  - **armé avant tout processus** : nommé mais impossible à armer — absent, refusé, déjà ouvert, un
    délai qui n'est pas celui du pilote —, le superviseur **refuse de démarrer**, la raison au
    journal, statut 1, aucun processus démarré [A] [test
    `a_watchdog_that_cannot_be_armed_is_a_refusal_to_start`] — sa sortie d'erreur fermée, le même
    statut [test `the_exit_status_holds_when_standard_error_is_closed`] ;
  - **désarmé par l'arrêt propre seul** : sur SIGTERM ou SIGINT, une fois chaque processus arrêté,
    le « magic close » du pilote Linux (`V`, puis la fermeture). Une mort — SIGKILL, une panique —
    ne le désarme pas, et la carte redémarre au délai [A] [test
    `sigint_disarms_the_watchdog_and_sigkill_leaves_it_armed`]. **Un arrêt qui laisse un
    survivant** (§ 7) n'est pas propre : le chien de garde est fermé sans `V`, laissé armé, la ligne
    `err` le dit, statut 1 — la carte redémarre au délai, plutôt qu'un processus vive sans personne
    pour le surveiller [A] [test `the_stop_ends_with_a_survivor_said_and_the_watchdog_armed`] ;
  - **son délai** est celui du pilote, que la configuration écrit (`timeout_s`, en secondes) : de
    2 s (40 tours de 50 ms : un tour qu'allongent un démarrage, une rafale de datagrammes ou un Pi
    chargé en reste loin) à 3 600 s [I] [test `config::tests::a_watchdog_named_is_its_device_and_its_timeout`].
    Le superviseur **ne le pose pas** : l'ioctl qui le pose ne s'écrit pas sans `unsafe`, que
    l'espace de travail interdit, et aucune dépendance sûre ne le fait (README de la crate,
    « Dependencies ») [I]. Il le **relit** avant d'ouvrir le périphérique, dans sysfs
    (`/sys/dev/char/MAJ:MIN/timeout`), et refuse de démarrer s'il diffère ; un périphérique dont le
    pilote ne le publie pas est armé, son délai dit non vérifié [test
    `watchdog::tests::a_timeout_the_driver_does_not_have_is_refused_before_the_device_is_opened`].

  **Ce qu'il couvre** : un superviseur figé (sa boucle ne tourne plus) ou mort, un noyau figé — la
  carte redémarre au délai après la dernière écriture. **Ce qu'il ne couvre pas** : la santé des
  processus, qui reste au superviseur — un processus figé ou mort est relancé, la carte ne l'est
  pas [A : deux juges du même fait divergent, et redémarrer la carte est une réponse trop lourde à
  ce que le superviseur sait relancer] ; un superviseur dont la boucle tourne mais qui ne relance
  plus bien (une faute de sa logique) ; le temps que la carte met à redémarrer et ce qu'elle perd
  d'ici là.

## 11. Ce qu'il ne fait pas

- **Il ne connaît pas les processus.** Ni leur rôle, ni leurs sockets, ni leurs dépendances : un nom,
  un programme, des arguments, une période, un repli fait de noms. Ajouter un processus est une
  entrée de configuration ; un repli aussi : ce que les processus font, et pourquoi l'un remplace
  l'autre, est à la configuration et à l'image qui l'écrit (§ 12), jamais au superviseur.
- **Il ne remplace pas sur un état.** Le repli ne part que sur des morts (la marque, § 7) : un
  processus qui bat et vit, mais mal, n'est jamais remplacé.
- **Il ne lit pas leurs états.** Il ne s'abonne à aucune socket ; un processus qui bat mais publie un
  état mauvais est l'affaire de ses abonnés.
- **Il n'impose aucun ordre de démarrage.** Tous démarrent au premier tour ; un processus dont le
  voisin manque a sa conduite écrite à son contrat.
- Il ne relaie pas leur sortie, et ne change ni leurs droits, ni leur priorité, ni leurs cœurs : c'est
  à l'image qui le lance (architecture, « Le moindre privilège », « Les cœurs »).
- S'il meurt lui-même (SIGKILL), ses processus lui survivent : c'est le chien de garde matériel qui
  répond de lui (§ 10), quand la configuration en nomme un — la carte redémarre. Sans chien de garde,
  personne.
- Il ne juge pas la santé des processus par le chien de garde : il le nourrit tant que sa boucle
  tourne (§ 10).

## 12. Ce qui reste

- **L'image** : livrée par #334. L'image produit (`4_Firmware/image/README.md`, « The product
  image ») lance le superviseur au démarrage (`/etc/init.d/S41cyclops`), sous son utilisateur, avec
  `CAP_KILL`, `CAP_SETUID` et `CAP_SETGID` et aucune autre capacité ; sa configuration réelle,
  `/etc/cyclops/supervisor.json` : la liaison sur l'UART, qui bat chaque seconde, le collecteur sur
  sa socket, qui bat aussi (#375, une entrée de la configuration, § 11), et la raquette portée sur
  le relais de la liaison, sans battement ; sa socket sous `/run`,
  `/run/cyclops-supervisor/supervisor.sock`, ouverte aux seuls processus qui battent ; chaque
  processus sous son utilisateur, sa sortie au journal sous son nom (`/usr/lib/cyclops/run`).
- **Le chien de garde matériel** : livré par #350 (§ 10). L'image produit le branche : le pilote du
  SoC (`bcm2835_wdt`) dans son noyau, sans `NOWAYOUT` ; `/dev/watchdog0` au seul utilisateur du
  superviseur (`/etc/mdev.conf`), sans capacité de plus ; `/etc/cyclops/supervisor.json` le nomme,
  délai 15 s, celui du pilote (`4_Firmware/image/README.md`, « The hardware watchdog »). Le
  redémarrage réel de la carte ne se joue pas sous qemu : il est aux gestes du README de l'image
  (« What the human checks »).
- **Le repli de l'image produit** : livré par #376 (§ 7). La liaison déclare le repli : elle et la
  raquette du relais arrêtées pour de bon, la raquette démarrée seule sur `/dev/ttyAMA0`, en
  `--serial`, sous son utilisateur — la configuration de l'image `shc` (E-1, #109), le dernier
  processus vital, pour ramener la monture. L'UART est ouvert aux deux utilisateurs, la liaison et la
  raquette ; un seul écrivain vivant à la fois est tenu par le superviseur (§ 7), et l'image le
  verrouille dans sa configuration (`4_Firmware/image/README.md`, « The fallback »).
- **Les processus qui battront** : le serveur LX200 et la raquette ne battent pas encore ; d'autres
  tickets. D'ici là, la configuration les déclare sans période, surveillés pour leur mort.
