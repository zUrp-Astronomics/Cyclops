# Contrat de la conduite et du droit de commande

**Date** : 2026-10-23
**Dernière révision** : 2026-10-24
**Statut** : actif — écrit avant son code : ni la conduite ni la garde du droit de commande dans
la liaison n'existent ; la face liaison du droit est au contrat de la socket (§ 4.8)
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-socket-liaison.md` (§§ 4.5, 4.6, 4.8, 9,
10.2, 10.7), `7_Docs/degradation-sync-teenastro.md` (§§ 0, 3, 5.11, 6, 12),
`7_Docs/contrat-teenastro.md` (§§ 0, 4.9, 6.4), `7_Docs/contrat-mise-en-service.md` (§§ 0, 1, 3 à
7, 9), `7_Docs/contrat-enregistrement.md` (§§ 3, 8, 10, 11)
**Dérivé de** : la machine à états de l'atelier (`plans/machine-etats.md`, en entier : §§ 2 à 7),
l'architecture fonctionnelle de l'atelier (`plans/architecture-fonctionnelle.md` § 4, « qui
commande », § 5, l'interface « La conduite », § 12, l'ordre), la spec de l'atelier (§ La tenue, le
classement des gestes ; § La mise en service), la note d'architecture de l'atelier
(`plans/architecture-processus.md`, « La règle du découpage », « Les frontières »), et les décisions
1 à 4 de l'architecte du 2026-10-23 (ticket #341), tenus hors de ce dépôt ; dans ce dépôt,
`7_Docs/contrat-socket-liaison.md` (« SOCK »), `7_Docs/degradation-sync-teenastro.md` (« la
dégradation », « DG »), `7_Docs/contrat-teenastro.md` (« CT », § 13), `7_Docs/contrat-superviseur.md`,
`7_Docs/contrat-camera-solveur.md`, la crate `4_Firmware/messages/` et le code de la liaison
(`4_Firmware/liaison/`)

## 0. Lire ce contrat

**Qui il lie.** Deux côtés, qui se codent et se testent chacun contre un faux de l'autre
(architecture, « Les frontières ») :
- **la conduite**, un processus de Cyclops à écrire, de l'anneau 2 (architecture fonctionnelle § 6) :
  elle ne tient que **le mode** et **le droit de commande** [A 2026-10-23, `machine-etats.md` § 6].
  Ses clients — le pointage, la caractérisation, l'interface (le HAT, la webapp) — lui demandent
  d'entrer dans un mode, d'en sortir ou d'abandonner ; elle dit à la liaison qui commande, et publie
  à tous le mode, actif ou suspendu, et son motif ;
- **la liaison**, qui **applique** le droit (règle 2) : c'est la seule garde qui survit au
  redémarrage d'un client (`machine-etats.md` § 6). Ce que la liaison accepte, publie et refuse au
  titre du droit est à SOCK § 4.8 ; ce contrat en dit la source et la table.

La boucle et les façades n'y sont liées que par ce qui les touche : la boucle détient le droit du
décalage de vitesse en Service (§ 1) ; les façades n'entrent dans aucun mode, leurs gotos vont au
pointage (architecture fonctionnelle § 3.10).

**Ce qu'il est.** La traduction en interface de `plans/machine-etats.md` (§§ 2 à 7) et de
l'architecture fonctionnelle (§§ 4 et 5). **Il ne les rediscute pas** : là où une case ne se traduit
pas, ou contredit une ligne d'un autre contrat, il le dit au § 12, avec ce qu'il a retenu.

**Les messages** sont ceux de la crate commune `cyclops-messages` : le `hello` et sa version, les
états en dernière valeur, les événements numérotés et « depuis n », les requêtes et leurs réponses
(toujours une), la table unique des motifs, le `heartbeat`, la file par client qui fait que publier
n'attend jamais. **Aucun second protocole** : ce contrat en dit l'usage par la conduite, comme SOCK
le dit pour la liaison et le contrat de la caméra et du solveur pour eux.

**Marques.**
- **[H]**, **[A]** : une décision de l'humain, de l'architecte, recopiée de sa source avec sa date ;
  sauf mention, la source est `plans/machine-etats.md`.
- **[décision n, #341]** : la décision n de l'architecte du 2026-10-23, écrite dans l'ordre de
  mission du ticket #341.
- **[I]** : un choix de ce contrat là où les sources laissent le comment ouvert ; son motif est
  donné. Le ticket qui code peut le contester, en le disant.
- **[à écrire `nom`]** : le test que le ticket qui code devra écrire.
- Un fait du code est cité `fichier:ligne`.

**Les instants** sont comptés sur `CLOCK_BOOTTIME`, en nanosecondes, champs `…_ns`, comme partout
(SOCK § 0).

## 1. Le mode et le droit, en bref

**Le mode est une intention ; la liaison est une permission** [A, `machine-etats.md` § 2]. Le mode
dit ce que Cyclops cherche à faire, donc quel module commande la monture. Les quatre machines déjà
écrites — la session de la liaison, la caméra, le superviseur, les phases de la tenue — disent ce qui
est possible : le mode ne passe jamais au-dessus d'elles ; un mode qui ne peut plus agir est
**suspendu**, pas forcé (§ 6).

**Les six modes** (`machine-etats.md` § 3), et leur nom sur le fil :

| Mode | `mode` | Qui commande la monture | Écritures durables sur la carte |
|---|---|---|---|
| Repos | `idle` | personne (la raquette, par le relais) | aucune |
| Mise en service | `commissioning` | la mise en service, dans la liaison [décision 4, #341] | la configuration de la mise en service |
| Caractérisation | `characterisation` | la caractérisation | les réglages que l'utilisateur a validés [H 2026-10-23, `scratchpad.md` 14:32 et 19:42] |
| Initialisation (OPM) | `initialisation` | le pointage | le modèle de ciel, la géométrie connue |
| Service | `service` | le pointage pour les gotos et les syncs, la boucle pour les décalages de vitesse | aucune (règle 6) |
| Push-to | `push_to` | personne | aucune |

Ne sont pas des modes (`machine-etats.md` § 3) : une panne, qui se lit dans les quatre machines et
suspend ; le recentrage, la perte du ciel, un recadrage, qui sont des phases ou des situations de la
tenue, dans Service ; la caractérisation passive, qui ne bouge aucun moteur.

**Le droit de commande** est ce que la conduite dit à la liaison pour chaque mode (§ 7). Il a trois
parts, que la liaison applique séparément (SOCK § 4.8) :

- **`mount`** — le rôle dont la liaison accepte les opérations qui commandent la monture : les gotos
  (`mount.goto_target`), les syncs (`mount.sync`), les mouvements des protocoles de caractérisation
  et les gestes d'OPM, quand ils entreront dans sa table ;
- **`rate_offset`** — le rôle dont elle accepte `mount.set_rate_offset` ;
- **`user_motion`** — ce que deviennent les trames du relais et de la voie qui bougent le tube
  (§ 5.1) : `pass`, ou le motif de leur refus ; les trames qui commencent le push-to en déduisent
  leur règle (§ 5.1) : refusées sous `mode_busy`, passées sous `pass` et `push_to`.
  *Remplace « (§ 5.1) : `pass`, ou le motif de leur refus » seul : E9 est tranché, les trames qui
  commencent le push-to suivent la règle des modes [A 2026-10-24, `machine-etats.md` § 9].*

| Mode | `mount` | `rate_offset` | `user_motion` |
|---|---|---|---|
| Repos | personne | personne | `pass` |
| Mise en service | `liaison` | personne | `mode_busy` |
| Caractérisation | `characterisation` | `characterisation` [I] | `mode_busy` |
| Initialisation | `pointing` | personne | `mode_busy`, sauf pendant le bail de centrage (§ 12, E1) |
| Service | `pointing` | `loop` [décision 1, #341] | `pass` |
| Push-to | personne | personne | `push_to` |

*Remplace « `mode_busy` (et § 12, E1) », ligne Initialisation : E1 est tranché — pendant le bail de
centrage, un mouvement à la main passe, d'où qu'il vienne [A 2026-10-24, `machine-etats.md` § 9].*

[I] **La caractérisation détient `rate_offset` en Caractérisation** : ses protocoles actifs comptent
« des échelons de `:SXRr` » (architecture fonctionnelle § 3.5), et c'est elle qui y commande. Si elle
les joue par ses propres opérations plutôt que par `mount.set_rate_offset`, cette part reste à
personne : son contrat le dira.

**En Service, le partage entre le pointage et la boucle** suit les phases de la tenue : pendant un
recentrage, la boucle est suspendue et son décalage de vitesse annulé avant la séquence, le sync
exigeant un décalage nul (architecture fonctionnelle § 4 ; SOCK § 4.6, P10). Ce partage est entre
le pointage et la boucle (leur interface, à écrire) ; **le droit ne change pas pendant un
recentrage** : la liaison refuse déjà un sync sous un décalage non nul (`not_still`).

**Ce que le droit ne couvre jamais** (SOCK § 4.8) : les lectures ; les trames du relais et de la voie
qui ne bougent pas le tube ; **l'arrêt**, toujours accepté ; **`:EMQ#`**, qui finit le push-to,
toujours passé comme l'arrêt, parce que c'est ce qui défait (§ 5.1) ; et ce qui défait ce qu'un
module a fait sous son droit (§ 4.3).
*Remplace « l'arrêt, toujours accepté ; et ce qui défait » : `:EMQ#` passe dans tous les modes
[A 2026-10-24, `machine-etats.md` § 9, E9].*

## 2. La socket, et qui est qui

### 2.1 La socket

- **Une socket Unix locale, en flux**, à `/run/cyclops/conduite.sock` [I : le répertoire de la
  liaison, `/run/cyclops/liaison.sock`, SOCK § 1]. Qui peut s'y connecter se règle par les droits du
  fichier, que l'image produit fixe avec un utilisateur par processus (#334).
- **La forme est celle de SOCK §§ 1 à 3 et 9**, sans rien de propre : la conduite parle la
  première, un `hello` (`peer` : `conduite`, `instance` : l'instant de son démarrage) ; le client
  répond par le sien ; il s'abonne aux états et aux événements, « depuis n » s'il revient vers la
  même instance ; chaque requête a sa réponse, une seule ; une ligne au plus 1 Mio ; publier
  n'attend jamais (`cyclops_messages::outbox`).
- **La conduite est aussi un client de la liaison** : elle s'abonne à son état, dont elle tire le
  suspendu (§ 6), et lui donne le droit sur cette connexion (§ 7).

### 2.2 Reconnaître un client : son utilisateur, pas son nom [décision 3, #341]

**Le droit ne se déclare pas, il se reconnaît.** Le `peer` du `hello` est un nom que le client
annonce (`4_Firmware/messages/src/message.rs:100-101`) : n'importe quel processus peut l'écrire, et
ni la conduite ni la liaison ne fondent rien dessus.

[I] **Ce qui fonde un rôle est l'utilisateur du processus**, que le noyau attache à la connexion
d'une socket Unix : `SO_PEERCRED`, lu par le serveur à l'acceptation, donne l'uid du client au moment
de sa connexion. Un client ne peut pas le choisir : il faudrait qu'il change d'utilisateur, ce que
seul un processus privilégié peut faire, et aucun processus de Cyclops ne l'est (architecture, « Le
moindre privilège »). C'est ce que #334 rend possible en donnant un utilisateur à chaque processus.
Motif du choix : c'est le seul attribut d'un client local que ni lui ni un autre client ne peuvent
falsifier, sans secret à distribuer ni à garder.

- **La table des rôles** donne, pour chaque rôle, son uid : `conduite`, `pointing`,
  `characterisation`, `loop`, `hat`, `webapp` [I : les noms de `peer` déjà employés, `pointing`,
  `hat`, `message.rs:100` ; les autres en suivent la forme]. C'est un paramètre de la liaison et de
  la conduite, que le déploiement écrit (#334) ; son option vient avec le code. `liaison` est un
  rôle sans uid : c'est la liaison elle-même, détentrice de `mount` en Mise en service.
- **Un client dont l'uid n'est dans aucune ligne** est un client sans rôle : il lit, s'abonne,
  demande les lectures ; tout ce qui demande un rôle lui est refusé (§ 4.4 ; SOCK § 4.8).
- [I] **Un uid nommé pour deux rôles** rend ces deux rôles indiscernables : le programme démarre
  quand même — la liaison doit relayer la raquette, dernier moyen de l'utilisateur —, ne reconnaît
  aucun des deux, et publie l'erreur de sa table (champ `roles_error` de son état) ; de même l'uid 0,
  qui n'a de rôle que si la table le nomme. Conséquence : un poste où tous les processus tournent
  sous un même utilisateur ne donne le droit à personne ; les suites hôte jouent les rôles comme des
  valeurs passées au moteur, sans utilisateurs, et seule la lecture de l'uid à l'acceptation se
  teste avec l'utilisateur du test [à écrire `un_client_sans_role_ne_commande_pas`] [à écrire
  `le_nom_annonce_ne_donne_aucun_role`].
- **Le rôle reconnu est publié** pour chaque client connecté, à côté du nom qu'il annonce (§ 3.1 ;
  SOCK § 4.8).

## 3. Ce qu'elle publie

### 3.1 L'état, en dernière valeur

Un `state` toutes les **250 ms**, même sans changement : c'est son signe de vie pour ses abonnés
(architecture, « Les frontières »). `body` :

| Champ | Ce qu'il dit |
|---|---|
| `software` | sa version |
| `mode` | le mode (§ 1), `since_ns` (son entrée), `entered_by` (le rôle qui l'a demandé ; `null` pour Repos, et pour Push-to, où personne ne le demande : la carte le montre, ligne 7a) |
| `generation` | le numéro du droit en vigueur (§ 7), de 1, de un en un, pour cette instance |
| `active` | vrai si le mode est actif ; faux s'il est suspendu |
| `suspended_by` | la liste des motifs qui le suspendent, chacun avec sa machine (`liaison`, `holder`) et son motif (§ 6) ; vide si actif |
| `command` | le droit que ce mode donne (`mount`, `rate_offset`, `user_motion`, § 1) |
| `liaison` | `connected`, l'`instance` de la liaison, et `applied`, la génération qu'elle a acceptée en dernier (§ 7) ; `applied` différent de `generation` veut dire que la liaison n'applique pas encore le droit publié |
| `holder` | la connexion du détenteur du mode : son rôle, son `peer` annoncé, son `instance`, ou rien (Repos, Push-to) |
| `commissioning` | ce que la conduite sait de la mise en service : `done` (vrai, faux, `unknown`), recopié de l'état de la liaison, qui le publie d'une **lecture de la carte** : la mise en service est faite si la carte la montre faite, quel que soit l'outil qui l'a écrite ; ce n'est ni la trace d'une opération jouée par Cyclops, ni un marqueur posé par lui (§ 5, ligne 2 ; § 12, E4) |
| `last_end` | la dernière sortie d'un mode : `mode`, `outcome` (§ 3.2), `reason`, `at_ns` |
| `clients` | les clients connectés, chacun avec son rôle reconnu ou `none`, et son `peer` annoncé (§ 2.2) |
| `roles_error` | une erreur de la table des rôles (§ 2.2), ou rien |

*Remplace « lu dans l'état de la liaison », ligne `commissioning` : E4 est tranché — la mise en
service faite est un fait de la carte, que la liaison constate en la lisant [A 2026-10-24,
`machine-etats.md` § 9]. Tant que la liaison ne publie pas cette lecture, `done` vaut `unknown`.*

### 3.2 Les événements, numérotés

Chacun porte `seq`, de 1, de un en un, pour cette instance, `at_ns`, `kind` et `body`. Elle garde les
**256** derniers, et les écrit aussi sur sa sortie d'erreur, son journal (comme SOCK § 3.2).

| `kind` | Quand | `body` |
|---|---|---|
| `mode_entered` | un mode commence | `mode`, `from`, `by` (le rôle ; `null` pour Push-to, ligne 7a), `id` (la requête ; `null` sans requête), `generation` |
| `mode_left` | un mode finit, vers un autre ou vers Repos | `mode`, `to`, `outcome` : `done`, `failed`, `aborted` (l'utilisateur), `released` (Service, la cible lâchée), `holder_gone` (le détenteur parti, § 8.2), `push_to` (la carte montre le push-to, ligne 7a), `push_to_ended` (Push-to fini : la carte ne le montre plus, ligne 7b) ; `reason` (un motif de la table, pour `failed`, ou ce que le détenteur a dit) ; `by` |
| `mode_suspended` | le mode passe de actif à suspendu, ou un motif s'ajoute | `mode`, `suspended_by` |
| `mode_resumed` | le dernier motif tombe | `mode`, `suspended_ns` (la durée de la suspension) |
| `liaison_lost`, `liaison_found` | la connexion à la liaison se perd ; elle revient (avec son `instance`, et si c'est une autre) | `instance` |
| `command_applied` | la liaison a accepté une génération du droit (§ 7) | `generation`, `waited_ns` |
| `refused` | une requête refusée | `action`, `id`, `reason`, `detail`, `role` |

Un client qui se reconnecte suit SOCK § 9 : la même `instance`, « depuis n » ; une autre, la conduite
a redémarré, il repart de l'état courant — et le mode est Repos (§ 8.3).

## 4. Ce qu'elle accepte

### 4.1 Les actions, et de qui

Chaque action n'est acceptée que du rôle que la table nomme, reconnu (§ 2.2) ; d'un autre, elle est
refusée `not_allowed`, et rien ne change.

| `action` | Arguments | De qui | Ce qu'elle fait |
|---|---|---|---|
| `mode.enter` | `mode` : `commissioning` | `hat`, `webapp` (l'utilisateur, par l'interface) | la ligne 1 de la table (§ 5) |
| | `mode` : `characterisation` | `characterisation` (l'utilisateur lance un protocole par l'interface, qui le demande à la caractérisation : architecture fonctionnelle § 5) | la ligne 2 |
| | `mode` : `initialisation` | `pointing` (l'interface lui demande `init.start`, CT § 13.1) | la ligne 3 |
| | `mode` : `service` | `pointing`, sur une cible : d'une app par la façade, de l'écran, ou un goto de la raquette publié par la liaison (`handset_gesture`, classe `target`) | la ligne 4 |
| | `mode` : `push_to` | personne, tant que l'opération qui commence le push-to n'est pas écrite (§ 11) : de tout client, la ligne 7 répond, qui la refuse — `push_to_handset_only` en Repos et en Service, `mode_busy` dans les modes qui commandent ; en Push-to, « — » (accepté, `changed` faux, rien ne part) [A 2026-10-24, `machine-etats.md` § 9, E9] | la ligne 7 |
| `mode.leave` | `generation` ; `outcome` : `done`, `failed` (avec `reason`), `released` (Service seulement) ; `then` : `service` ou rien (Initialisation seulement) | le détenteur du mode (§ 4.2) | les lignes 8 et 9 ; `released`, la ligne 13 en Service |
| `mode.abort` | `generation` facultative | `hat`, `webapp` | la ligne 6 : vers Repos, en défaisant ; en Push-to, la liaison finit d'abord le push-to sur la carte (`:EMQ#`) |
| `mode.suspend` | `generation` ; `reason` : `camera_absent`, `no_solve`, `board_changed` | le détenteur, en Caractérisation et en Initialisation | les lignes 12 et 15 (§ 6) |
| `mode.resume` | `generation` ; `reason` | le détenteur | lève le motif qu'il avait posé (§ 6) |

- [I] **`generation`** nomme le droit sur lequel le client se fonde : une demande pour une
  génération qui n'est plus celle en vigueur — le détenteur finit son Initialisation alors que
  l'utilisateur vient d'abandonner — est refusée `wrong_step`, et rien ne change. Motif : sans elle,
  une fin en retard ferait sortir du mode suivant. `mode.abort` sans `generation` abandonne le mode en
  vigueur, quel qu'il soit : l'utilisateur peut toujours abandonner (règle 4).
- *Remplace, ligne `mode.enter` `push_to`, « `pointing`, `hat`, `webapp` [I : le pointage sert la
  position poussée ; l'utilisateur peut le demander de l'interface] » : commencer le push-to par
  l'interface est refusé tant que son opération n'est pas écrite — il lui faut une cible posée, et
  avec 0001 il coupe les moteurs ; l'utilisateur le prend à la raquette, et c'est la carte qui met
  la conduite en Push-to (ligne 7a) [A 2026-10-24, `machine-etats.md` § 9, E9]. La règle « d'un
  autre rôle, `not_allowed` » ne s'y applique pas : `not_allowed` dirait un droit qui manque, alors
  que c'est l'opération qui manque [I].*
- **Une case « — » du § 7 de la machine** est rendue acceptée, `changed` faux : l'événement ne change
  pas le mode, ce n'est pas une erreur. Ainsi une nouvelle cible en Service, où le pointage prend la
  cible sans que le mode bouge [I : la case dit « — (nouvelle cible) »].
- **La réponse** d'une action qui change le mode n'arrive qu'après que la liaison a accepté le droit
  nouveau, ou, la liaison absente, aussitôt, avec `applied` faux (§ 7) : `{"mode", "generation",
  "changed", "applied"}`. Un module ne commande donc qu'après sa réponse.

### 4.2 Le détenteur d'un mode

Le détenteur est **la connexion** qui est entrée dans le mode : `characterisation` en
Caractérisation, `pointing` en Initialisation et en Service. En Mise en service, c'est la liaison,
qui n'est pas cliente de la conduite : la conduite lit sa fin dans son état (§ 5, lignes 8 et 9). Repos
et Push-to n'ont pas de détenteur : `mode.leave` y est refusé `not_allowed`.

[I] La boucle n'est pas un détenteur : elle détient une part du droit en Service (`rate_offset`),
mais n'entre dans aucun mode ; elle ne demande rien à la conduite.

### 4.3 Défaire, après le retrait du droit

La règle 4 veut qu'un abandon défasse proprement : un protocole s'arrête, une valeur volatile revient
à sa valeur enregistrée, une séance s'abandonne (DG § 4.7). Ce qui défait vient souvent **après** que
le droit a changé : le pointage abandonne sa séance une fois le mode passé en Repos. [I] **Une
opération qui défait ce qu'un rôle a fait sous son droit est acceptée de ce rôle, droit retiré** :
`mount.cancel_rate_offset` (l'arrêt, toujours accepté de tous, SOCK § 4.8), l'abandon de la séance de
Cyclops (point 5), la restauration d'une valeur volatile (le réglage, § 11). Motif : la refuser
laisserait la carte dans l'état que l'abandon devait défaire. Chaque opération qui défait le dit à
son entrée dans la table de la liaison ; aucune ne fait bouger le tube vers rien de neuf.

### 4.4 Ses refus

| Motif | Quand |
|---|---|
| `mode_busy` (nouveau, § 9) | la table du § 5 dit « refusé » : un autre mode tient la monture |
| `commissioning_needed` (nouveau) | une caractérisation demandée en Repos, la mise en service n'étant pas faite (ligne 2) |
| `push_to_handset_only` (nouveau) | `mode.enter` `push_to` en Repos ou en Service : l'opération qui commence le push-to n'est pas écrite, il se prend à la raquette (ligne 7) |
| `push_to` (existant) | une cible demandée en Push-to (ligne 4) |
| `not_allowed` (nouveau) | une action d'un rôle que la table du § 4.1 ne nomme pas, ou d'un client sans rôle ; `mode.leave`, `mode.suspend`, `mode.resume` d'une connexion qui n'est pas le détenteur |
| `wrong_step` (existant) | une `generation` qui n'est plus en vigueur (§ 4.1) |
| `bad_request` (existant) | avant le `hello` ; un argument manquant, de trop ou mal typé ; un `mode` inconnu ; `then` hors de l'Initialisation ; `released` hors de Service ; un motif de suspension hors de la liste ; `mode.suspend` en Service, où la perte du ciel est une phase de la tenue, pas du mode (ligne 12) |
| `unknown_action`, `incompatible_version` (existants) | comme SOCK §§ 2 et 4.4 |

Un refus ne change rien, et est l'événement `refused`.

## 5. La table des transitions

La table de `machine-etats.md` § 7, entière, ligne pour ligne, dans le même ordre. Chaque case dit
l'action, la réponse de la conduite et, quand le droit change, ce que fait la liaison. « — » : le mode
ne change pas. « droit → *mode* » : la conduite donne à la liaison le droit du mode, celui du § 1.

**Ce que fait la liaison à chaque changement de droit** (SOCK § 4.8), une fois pour toutes ici : une
opération commencée va à son terme (SOCK § 4.2) ; une requête encore en file est jugée sur le droit
nouveau à sa sortie de la file ; si la part `rate_offset` change de rôle et qu'un décalage de vitesse
de Cyclops est relu, la liaison l'annule elle-même (cause `command`).

| Événement ↓ / Mode → | Repos | Mise en service | Caractérisation | Initialisation | Service | Push-to |
|---|---|---|---|---|---|---|
| **1.** l'utilisateur lance la mise en service — `mode.enter` `commissioning`, de l'interface | → Mise en service ; droit → Mise en service : `mount` à la liaison, qui joue sa mise en service | — | refusé `mode_busy` | refusé `mode_busy` | refusé `mode_busy` | refusé `mode_busy` |
| **2.** l'utilisateur lance une caractérisation — `mode.enter` `characterisation`, de la caractérisation | → Caractérisation si `commissioning.done` est vrai — la lecture de la carte que la liaison publie (§ 3.1) ; droit → Caractérisation. Sinon refusé `commissioning_needed` (§ 12, E4) | refusé `mode_busy` | — | refusé `mode_busy` | refusé `mode_busy` | refusé `mode_busy` |
| **3.** l'utilisateur lance l'init (OPM) — `mode.enter` `initialisation`, du pointage | → Initialisation ; droit → Initialisation | refusé `mode_busy` | refusé `mode_busy` | — | → Initialisation ; droit → Initialisation : `rate_offset` retiré à la boucle, la liaison annule son décalage (DG S98) | refusé `mode_busy` |
| **4.** une cible (goto d'une app, de la raquette, de l'écran) — `mode.enter` `service`, du pointage ; pour la raquette, d'abord sa trame au relais | → Service ; droit → Service. Le goto de la raquette est relayé (`user_motion` `pass`), puis le pointage demande Service sur sa classe `target` | refusé `mode_busy` ; le goto de la raquette n'est pas envoyé (`user_motion` `mode_busy`, § 5.1) | refusé `mode_busy` ; de même | refusé `mode_busy` [A] ; de même | — : accepté, `changed` faux ; le pointage prend la nouvelle cible ; le goto de la raquette est relayé | refusé `push_to` ; le goto de la raquette n'est pas envoyé (`push_to`) |
| **5.** un mouvement de l'utilisateur (joystick, flèches d'une app, `move` de la voie) — au relais et à la voie, `user_motion` | relayé ; le mode reste Repos | refusé `mode_busy`, rien sur le fil, sauf l'arrêt | refusé `mode_busy`, rien sur le fil, sauf l'arrêt | refusé `mode_busy`, rien sur le fil, sauf l'arrêt ; pendant le bail de centrage du pointage, un mouvement à la main passe, le joystick relayé comme le `move` de la voie (§ 12, E1) | relayé ; un recadrage : la position relâchée devient la cible (le pointage, sur la classe `reframe`) | refusé `push_to` (moteurs coupés), rien sur le fil |
| **6.** l'utilisateur abandonne — `mode.abort`, de l'interface | — : accepté, `changed` faux | → Repos ; droit → Repos : la liaison arrête l'opération entre deux étapes, et ce qui est écrit le reste (`contrat-mise-en-service.md` § 4.6 ; § 11) | → Repos ; droit → Repos : la caractérisation arrête son protocole et fait revenir la valeur volatile (§ 4.3) ; la liaison annule le décalage | → Repos ; droit → Repos : le pointage abandonne sa séance (DG § 4.7 ; § 4.3) | → Repos ; droit → Repos : la liaison annule le décalage de la boucle | → Repos, toujours accepté (règle 4) : la conduite demande d'abord à la liaison de finir le push-to sur la carte, `mount.end_push_to` (`:EMQ#`, SOCK § 4.8), qui ne demande aucune part du droit : c'est ce qui défait ; puis droit → Repos. Une lecture postérieure à sa réponse qui montre encore le push-to ramène en Push-to par la ligne 7a, et le dit (`mode_entered`, `from` `idle`). La liaison absente, rien ne part : le mode passe en Repos (§ 7), et la ligne 7a le ramène en Push-to à son retour si la carte le montre encore. Ce que `:EMQ#` fait des moteurs avec 0001 : à venir avec 0001 au CT |
| **6a.** l'utilisateur demande le push-to à la raquette, par le relais (`:EMS#`, `:EMA#`, `:EMU#`) — au relais, la règle que ces trames déduisent de `user_motion` (§ 5.1) | relayé (`pass`) ; la carte le montre à la relecture : la ligne 7a, → Push-to | refusé `mode_busy`, rien sur le fil | refusé `mode_busy`, rien sur le fil | refusé `mode_busy`, rien sur le fil, même pendant le bail de centrage : il ne couvre que les mouvements à la main | relayé (`pass`) ; la carte le montre à la relecture : la ligne 7a, → Push-to, la cible lâchée et dite | — : relayé (`push_to`) : choisir un objet de plus est le geste courant de la page push-to de la raquette |
| **7.** l'utilisateur demande le push-to à l'interface — `mode.enter` `push_to` | refusé `push_to_handset_only`, tant que l'opération qui commence le push-to n'est pas écrite (§ 11) | refusé `mode_busy` | refusé `mode_busy` | refusé `mode_busy` | refusé `push_to_handset_only`, de même | — : accepté, `changed` faux, rien ne part |
| **7a.** la carte montre le push-to (octet 5 bit 2), d'où qu'il vienne — la raquette (ligne 6a), un autre client de la carte, un reste — : lu par la conduite dans l'état de la liaison, `mount.status.push_to` (SOCK § 3.1), à chaque lecture nouvelle (`mount.reading`) ; la conduite change le mode | → Push-to ; droit → Push-to | → Push-to, comme son abandon : ce que fait la case Mise en service de la ligne 6 ; `mode_left` `push_to` ; droit → Push-to | → Push-to, comme son abandon : ce que fait la case Caractérisation de la ligne 6 (défaire) ; `mode_left` `push_to` ; droit → Push-to | → Push-to, comme son abandon : ce que fait la case Initialisation de la ligne 6 (abandon de la séance) ; `mode_left` `push_to` ; droit → Push-to | → Push-to : le pointage lâche sa cible et le dit (DG S99) ; `mode_left` `push_to` ; droit → Push-to : la liaison annule le décalage de la boucle | — |
| **7b.** la carte ne montre plus le push-to — une lecture nouvelle qui montre l'octet 5 bit 2 à 0, lue de même | — | — | — | — | — | → Repos (`mode_left` `push_to_ended`) ; droit → Repos |
| **8.** la fin du mode, réussie — `mode.leave` `done`, du détenteur ; en Mise en service, lue dans l'état de la liaison | — : sans détenteur, `mode.leave` est refusé `not_allowed` | → Repos ; droit → Repos | → Repos, la fiche publiée (par la caractérisation) ; droit → Repos | avec `then` `service` (le pointage avait une dernière cible voulue) → Service, droit → Service ; sans → Repos, droit → Repos [A] | — : accepté, `changed` faux ; Service n'a pas de fin à lui (lignes 6, 7a, 13) | — : sans détenteur, refusé `not_allowed` |
| **9.** la fin du mode, en échec — `mode.leave` `failed`, `reason` | — : refusé `not_allowed` | → Repos, motif dit (`mode_left.reason`) ; droit → Repos | → Repos, motif dit ; la caractérisation défait ses valeurs volatiles (§ 4.3) ; droit → Repos | → Repos, « monture sans modèle » (le signal du pointage, DG § 3.1) ; droit → Repos | — : accepté, `changed` faux | — : refusé `not_allowed` |
| **10.** la liaison passe Hors session, Lecture seule ou Réconciliation — lu dans l'état de la liaison (§ 6) | — | suspendu, motif de la liaison | suspendu, motif de la liaison : le protocole s'arrête (la caractérisation) | suspendu (DG § 4.7) | suspendu (DG § 3.1, l. 447-456) | — |
| **11.** le motif tombe — à la relecture de l'état de la liaison | — | reprise | reprise : le protocole en cours recommence ; ce qu'il a déjà enregistré reste utilisable [A] | reprise ; une séance ouverte s'interrompt (`:AB#`, « monture sans modèle »), sauf si elle s'est close sur sa dernière étoile (DG § 4.7) — au pointage | reprise | — |
| **12.** ciel perdu (caméra, solveur) — `mode.suspend` `camera_absent` ou `no_solve`, du détenteur ; `mode.resume` au retour | — | — | suspendu, si le protocole a besoin du ciel : le détenteur seul le sait, et le dit | suspendu | — pour le mode : la contre-réaction se coupe à `‹aveugle max›`, et la tenue passe à l'aveugle, `blind`, l'anticipation d'une fiche valide continuant sans délai qui l'arrête ; sans fiche valide, `suspended` — dans les deux cas avec `no_solve`, ou `camera_absent` si la caméra manque (contrat de la caméra et du solveur § 3.5 ; DG S89) —, des phases que publie le pointage ; `mode.suspend` refusé `bad_request` | — |
| **13.** un geste de la raquette qui mène ailleurs (park, maison, goto alt-az) — au relais, `user_motion` | — : relayé | refusé par la liaison : la trame n'est pas envoyée (§ 5.1) ; suspendu si la carte le montre fait malgré tout (§ 12, E3) | de même | de même | relayé ; le pointage lâche sa cible (`released`, CT § 13.2) et demande `mode.leave` `released` → Repos, et le dit ; droit → Repos | — : la trame n'est pas envoyée (`push_to`) ; les moteurs coupés, la carte l'aurait refusée |
| **14.** la veille : « le modèle n'explique plus » | — | — | — | — | — : la caractérisation passive, puis la proposition ; la conduite ne fait rien (règle 7) | — |
| **15.** la configuration de la carte change hors de Cyclops | — | — | suspendu, la mesure en cours ne vaut plus : `mode.suspend` `board_changed`, du détenteur, qui la reprend par `mode.resume` quand il a recommencé sa mesure sur la configuration nouvelle [I] | — | — pour le mode : la fiche marquée périmée (son empreinte), au contrat de la fiche | — |
| **16.** le propriétaire du mode redémarre (§ 8 ; § 12, E2) | Repos | Repos : une autre instance de la liaison, `holder_gone` | Repos : la connexion de la caractérisation fermée, `holder_gone` | Repos (DG § 4.7, la marque de séance) : celle du pointage, `holder_gone` | Repos : celle du pointage, `holder_gone` | Repos |

*Remplace, ligne 2, « → Caractérisation si `commissioning.done` est vrai » sans dire ce qu'il est :
c'est une lecture de la carte (§ 12, E4). Remplace, ligne 5, colonne Initialisation, « refusé
`mode_busy`, rien sur le fil, sauf l'arrêt (et § 12, E1) » : E1 est tranché ; les gestes qui mènent
ailleurs restent refusés pendant le bail (ligne 13), l'arrêt passe toujours [A 2026-10-24,
`machine-etats.md` § 9]. Le mécanisme du bail est à 1d (SOCK § 10.7). Remplace, ligne 6, colonne Mise
en service, « la liaison arrête sa mise en service et la défait (§ 11) » : l'abandon ne réécrit rien
en arrière [A 2026-10-24, `machine-etats.md` § 9 ; `contrat-mise-en-service.md` § 9, É1].*

*E9 est tranché [A 2026-10-24, `machine-etats.md` §§ 7 et 9] : le push-to suit la carte. Remplace,
ligne 4, colonne Push-to, « refusé `mode_busy` » : une cible reste refusée `push_to` en Push-to, où
aucun autre mode ne tient la monture. Remplace, ligne 6, colonne Push-to, « → Repos ; droit →
Repos » : la liaison finit d'abord le push-to sur la carte. Remplace la ligne 7, « l'utilisateur
demande le push-to — `mode.enter` `push_to` | → Push-to ; droit → Push-to | refusé `mode_busy` |
refusé `mode_busy` | refusé `mode_busy` | → Push-to ; droit → Push-to : la liaison annule le
décalage | — » : l'interface ne commence pas de push-to tant que son opération n'est pas écrite ;
c'est la carte qui met en Push-to (ligne 7a). Remplace, ligne 8, colonne Service, « (lignes 6, 7,
13) » : Service finit en Push-to par la ligne 7a. Les lignes 6a, 7a et 7b sont nouvelles, dans l'ordre
de la machine. Aucune case de la ligne 7a ne suspend : à la reprise, le tube repartirait contre le
geste de l'utilisateur.*

*Remplace, ligne 12, colonne Service, « la tenue passe `suspended` (`no_solve` ; `camera_absent` si
la caméra manque, […]), une phase que publie le pointage » : sans ciel, Cyclops continue sur la
fiche ; ce qui arrête l'anticipation est une perte de validité, jamais un délai (DG S89)
[H 2026-10-24 ; `plans/survie.md` § 5.1].*

Une ligne 16 de la conduite elle-même : sa propre relance ramène tout en Repos (§ 8.3).

[à écrire `chaque_case_de_la_table`] : un test de la conduite par case, contre un faux de la
liaison et des faux de ses clients — la table du § 7 de la machine « est son code, et se teste
seule » (`machine-etats.md` § 6).

### 5.1 Les trames du relais et de la voie qui bougent le tube [décision 2, #341]

Le classement est celui de la spec, § La tenue, par l'effet sur le tube [A 2026-10-17], dont le CT
§ 13.2 donne les chemins de la raquette :

| Effet | Trames | Sous le droit |
|---|---|---|
| **il mène le tube vers une cible du ciel** | `:MS#`, `:MU#` | `user_motion` : la ligne 4 |
| **il le mène ailleurs** | `:MA#` (goto en hauteur-azimut), `:hC#` (maison), `:hP#` (parc), `:M@<n>#` (spirale, CT § 13.3, proposition 8) | `user_motion` : la ligne 13 |
| **il le déplace à la main** | `:Mn#`, `:Ms#`, `:Me#`, `:Mw#` ; le `move` `start` de la voie (1d) | `user_motion` : la ligne 5 |
| **il le rend à la main de l'utilisateur** : il commence le push-to, qui pose `PushtoStatus` (`fake-mount/upstream/TeenAstroMainUnit/Command_E.cpp:115-133`) ; la carte refuse alors les mouvements (CT § 13.1, la ligne `move`) | `:EMS#`, `:EMA#`, `:EMU#` | **leur règle se déduit de `user_motion`** : refusées sous `mode_busy` (Mise en service, Caractérisation, Initialisation, y compris pendant le bail de centrage), rien sur le fil ; passées sous `pass` (Repos, Service) et sous `push_to` (en Push-to, où c'est le geste courant : un objet de plus). La ligne 6a |
| **il l'arrête** | `:Qn#`, `:Qs#`, `:Qe#`, `:Qw#`, `:Q#` ; le `move` `stop` de la voie, sa ligne d'arrêt (SOCK § 10.6) | **toujours passé**, dans tous les modes |
| **il finit le push-to** : `PushtoStatus` à `PT_OFF`, réponse `1`, sans garde (`Command_E.cpp:134-136`) | `:EMQ#` | **toujours passé**, dans tous les modes, comme l'arrêt : c'est ce qui défait |
| **il ne le bouge pas** | les lectures ; les poses de cible (`:Sr…`, `:Sd…`, `:Sz…`, `:Sa…`) ; les syncs (`:CM#`, `:CA#`, `:CU#`, `:hF#`, `:hO#`) ; le suivi (`:T…#`), `:hR#`, `:R<n>#` ; les séances et leurs étoiles (`:A…#`) ; le côté de pilier, la position utilisateur, l'heure et le lieu, les réglages ; de la page push-to de la raquette, `:ECS#` — en push-to, le tube et les codeurs synchronisés sur la cible, un sync ; hors du push-to, il ne fait rien d'autre que répondre `1#` (`Command_E.cpp:60-80`, `:76-78`) — et `:ED#`, l'écart à la cible, une lecture (`:87-110`) | **passé dans tous les modes**, sous les gardes du relais (SOCK § 10.2) |

*Remplace, ligne « il ne le bouge pas », « le push-to de la raquette » : les trames qui commencent le
push-to ne sont plus parmi les trames immobiles, et `:EMQ#` passe toujours ; `:ECS#` et `:ED#`
gardent leur classe [A 2026-10-24, `machine-etats.md` § 9, E9, qui précise la décision 2 de #341].*

- [I] **Les trames de mouvement que la raquette n'envoie pas** sont rangées avec le déplacement à la
  main : `:M1…#` et `:M2…#` (`fake-mount/upstream/TeenAstroMainUnit/Command_M.cpp:14-15`), `:Mg…#`
  (`:90`), `:MP#` (`:182`) et `:Malign#` (`:196`), qui font bouger un axe ou lancent un goto ; `:M?…#`
  (`:243`) est une prédiction, elle passe. Motif : un client du relais qui n'est pas la raquette ne
  doit pas contourner le droit par une trame que le classement ne nommerait pas.
- **`:MF#`**, le retournement : § 12, E5.
- **Une trame refusée n'atteint pas la carte**. [I] La raquette reçoit un refus sous la forme de
  réponse que la table de TeenAstro donne à la trame (`4_Firmware/liaison/src/lx200.rs:86-96`) : un
  caractère (`:MS#`, `:MU#`, `:MA#`, `:MF#`, `:MP#`, `:Malign#` ; `:EMS#`, `:EMA#`, `:EMU#`,
  `lx200.rs:65-66`) : `5`, comme la proposition 3 (CT § 13.3) ; un booléen court (`:hC#`, `:hP#`,
  `:M@<n>#`, `:M1…#`, `:M2…#`) : `0` ; une trame sans
  réponse (`:Mn#`, `:Ms#`, `:Me#`, `:Mw#`, `:Mg…#`) : rien. La liaison le dit (`relay_stopped`,
  `why` : le motif de `user_motion`). Motif :
  la raquette portée ne connaît que les réponses de la carte ; une réponse qu'elle ne sait pas lire la
  ferait attendre son délai, et redémarrer après quatre (DG F10).
- **Une trame qui ne bouge pas le tube peut quand même ruiner une mesure** (`:Td#` pendant un
  protocole, un réglage relayé) : elle passe, et c'est la ligne 15 (la configuration change hors de
  Cyclops) ou la ligne 10 (une hypothèse rompue, H6 par `:SXEO`) qui suspend. Le droit garde le
  mouvement, pas la configuration [décision 2, #341 : « les lectures et les trames qui ne bougent pas
  le tube passent dans tous les modes »].
  *Remplace « H6 au push-to » : un push-to relu ne suspend plus, il met en Push-to (ligne 7a)
  [A 2026-10-24, E9].*

## 6. Le suspendu

**Règle 3** : chaque mode est actif ou suspendu ; il est suspendu quand une machine du § 1 de la
machine lui retire ce dont il a besoin, avec le motif de cette machine, et reprend seul quand le motif
tombe, constaté par relecture. **Le suspendu ne change pas le droit** : le détenteur le garde, et la
liaison refuse d'elle-même, par ses propres gardes, ce que sa machine rend impossible. Le suspendu dit
à l'utilisateur pourquoi rien n'avance, et au détenteur qu'il doit s'arrêter.

**Deux sources, selon qui peut juger** [I] :
- **la liaison, lue par la conduite** : la conduite est abonnée à son état, et juge elle-même, à
  chaque état reçu, ce qui suspend et ce qui tombe ;
- **le détenteur, qui le dit** (`mode.suspend`, `mode.resume`) : pour le ciel, seul le détenteur sait
  si son protocole en a besoin (ligne 12), et l'âge d'une solution est jugé par son lecteur (contrat
  de la caméra et du solveur § 5) ; pour la configuration changée, seul le détenteur sait si sa mesure
  en dépend (ligne 15). Motif : la conduite ne tient que le mode ; juger le ciel lui ferait lire la
  caméra et le solveur, et décider à la place du module qui commande.

| Machine (`machine-etats.md` § 1) | Ce que la conduite lit, ou reçoit | Motif publié (`suspended_by`) | Modes suspendus | La reprise |
|---|---|---|---|---|
| **La session de la liaison** : Hors session | `session` : `searching`, `mute` (SOCK § 3.1) | `mount_searching`, `mount_mute` | Mise en service, Caractérisation, Initialisation, Service | à l'état qui montre `identified` |
| La session : la version | `session` : `unexpected_version` | `mount_unexpected_version` | les mêmes | de même |
| **Lecture seule** (DG § 3.1, l. 397-403) : H4 ou H5 rompue ; H6 tombée autrement que par le push-to, par `:SXEO` (`:GXEO#` ≠ `0#`, invisible à l'octet 5) | `hypotheses`, et `mount.status.push_to` à 0 | `hypothesis_broken` | les mêmes | à l'état qui les montre tenues |
| **Le push-to relu** (octet 5 bit 2) : H6 rompue par lui | `mount.status.push_to` | aucun : ce n'est pas une suspension, c'est la ligne 7a, → Push-to | aucun | — : la ligne 7b, → Repos |
| Lecture seule : une séance d'alignement | `handset.aa_session`, `sync.suspended` cause `aa_session` (depuis la mineure qui code le sync), l'octet 99 et la phase relus | `handset_session`, `session_open` | les mêmes | à l'état qui ne la montre plus |
| Lecture seule : le côté de pilier | `handset.pier_side_request` ; `sync.suspended` cause `pier_side` | `pier_side` | les mêmes | de même |
| Lecture seule : les échecs répétés | `sync.suspended` cause `repeated_failures` | `repeated_failures` | les mêmes | à la fin de `‹pause›`, relue |
| **La liaison absente** | sa connexion fermée, ou son état muet plus de `‹silence liaison›` (§ 10) | `liaison_absent` (nouveau) | les mêmes | à son retour (§ 7) |
| **La caméra** et le solveur | `mode.suspend` du détenteur | `camera_absent` (la caméra `searching`, `lost`, `refused`), `no_solve` (pas de solution assez jeune) | Caractérisation, si le protocole a besoin du ciel ; Initialisation | `mode.resume` du détenteur, quand il relit une solution valide |
| **La configuration de la carte** changée hors de Cyclops | `mode.suspend` du détenteur | `board_changed` (nouveau) | Caractérisation | `mode.resume` |
| **Le superviseur** : figé, arrêté, relancé, « ne tient pas » | — : il ne publie rien (contrat du superviseur § 11) | aucun | aucun : un module figé est tué, puis relancé ; **sa relance est la ligne 16**, Repos, pas une suspension (§ 8) | — |
| **Les phases de la tenue** | — : elles vivent dans Service (`machine-etats.md` § 3) | aucun | aucun : le recentrage, la tenue à l'aveugle (`blind`), la tenue `suspended`, un recadrage ne suspendent pas le mode ; ni l'écart inexpliqué (`suspended`, motif `unexplained_shift`) : Service garde son droit, et le pointage attend la demande de reprise de l'utilisateur (DG S90, « L'écart inexpliqué ») | — |

- *Remplace, ligne Lecture seule, « H4 à H6 rompues | `hypotheses` » : **le § 6 ne suspend plus
  aucun mode pour un push-to relu** ; `hypothesis_broken` ne reste que pour H6 tombée autrement, par
  `:SXEO` [A 2026-10-24, `machine-etats.md` § 9, E9]. La liaison publie H6 rompue dans les deux cas
  (`4_Firmware/liaison/src/engine.rs:1137-1160`) : la conduite les départage par
  `mount.status.push_to`, du même état. La ligne « Le push-to relu » est nouvelle.*
- *Remplace, ligne « Les phases de la tenue », « le recentrage, la tenue `suspended`, un recadrage
  ne suspendent pas le mode » seul : la tenue à l'aveugle et l'écart inexpliqué sont des phases de
  la tenue, pas des suspensions du mode [H et A 2026-10-24 ; DG S89, S90].*
- *Remplace, ligne « une séance d'alignement », « (depuis `2.1`) » : aucun numéro n'est plus réservé
  à ce qui n'est pas codé, le ticket qui code l'écrit (SOCK § 10.7 ; décision de l'architecte du
  2026-10-24, #363).*
- **Repos et Push-to ne sont jamais suspendus** : rien n'y est visé (lignes 10 à 12 et 15 : « — »).
- **Plusieurs motifs** se cumulent dans `suspended_by` ; le mode reprend quand le dernier tombe.
- **Ce que fait le détenteur** au suspendu est à lui : la caractérisation arrête son protocole, et le
  recommence à la reprise [A] ; le pointage suit la DG § 4.7 en Initialisation, et sa tenue la DG
  § 3.1 en Service (en Lecture seule, rien d'autre que l'annulation du décalage de vitesse de la
  boucle, par elle) (*Remplace « l'annulation de son propre décalage de vitesse, par la boucle »,
  qui le disait du pointage : E7*). La liaison, elle, a déjà refusé ce que sa machine interdit.
- La Réconciliation : § 12, E6.

## 7. Ce qu'elle dit à la liaison

**La conduite seule donne le droit** (SOCK § 4.8), par l'action `command.set` de la liaison, sur sa
connexion à la liaison, reconnue au rôle `conduite` (§ 2.2) :

| Argument | Ce que c'est |
|---|---|
| `generation` | le numéro de ce droit, croissant pour cette instance de la conduite |
| `mode` | le mode qu'il sert : publié et journalisé par la liaison, qui ne décide rien dessus [I : la liaison applique un droit, pas une intention, `machine-etats.md` § 6, « Pourquoi pas la liaison »] |
| `mount`, `rate_offset` | un rôle (§ 2.2), `liaison` pour `mount` en Mise en service, ou `null` |
| `user_motion` | `pass`, ou le motif du refus des trames qui bougent le tube : `mode_busy`, `push_to` |

- **À chaque changement de mode**, la conduite envoie le droit nouveau, et n'annonce le mode (sa
  réponse au client, `mode_entered`) qu'à la réponse de la liaison ; l'état publie la génération
  acceptée (`liaison.applied`) et `command_applied` la date.
- **Une demande refusée par la liaison** (`bad_request` : un rôle inconnu ; `not_allowed`) est une
  faute de la conduite ou de sa table : la conduite garde le mode qu'elle avait, refuse l'action à son
  client avec le motif de la liaison, et le journalise [I].
- **La liaison absente** — sa connexion fermée, ou son état muet plus de `‹silence liaison›` : le
  mode change quand même (une cible, un abandon), suspendu `liaison_absent` s'il n'est ni Repos ni
  Push-to ; la conduite donne le droit en vigueur **dès que la liaison revient**, avant toute autre
  requête.
- **Une autre instance de la liaison** (son `hello`) : la liaison a redémarré, et repart sans droit
  (§ 8.4). Si le mode était la Mise en service, il finit (`holder_gone`, ligne 16) ; sinon la conduite
  redonne le droit en vigueur, sous une nouvelle génération.

## 8. La conduite qui disparaît, se fige ou redémarre

### 8.1 Le principe

**Un redémarrage du propriétaire du mode ramène en Repos** (règle 5) : il ne rejoue pas l'histoire
(architecture, « Les frontières »). **Une opération commencée va à son terme** (SOCK § 4.2). La
liaison tient les deux ensemble : le droit est lié à la connexion de la conduite qui l'a donné.

### 8.2 Un détenteur qui part

Le détenteur est une connexion (§ 4.2). Quand elle se ferme — un module mort, tué parce que figé,
relancé —, la conduite revient en Repos, `mode_left` `holder_gone`, et donne le droit de Repos
(ligne 16) [I : un détenteur relancé ne tient plus rien, « un pointage redémarré ne tient aucune
cible », architecture, « Les frontières »]. Le module relancé redemande son mode s'il le veut,
comme une première fois. La boucle n'est pas un détenteur (§ 4.2) : sa relance ne change pas le mode ;
son bail expire (SOCK § 4.5).

### 8.3 La conduite elle-même

| Ce qui arrive | Ce que fait la liaison | Ce que fait la conduite |
|---|---|---|
| **elle disparaît** : sa connexion à la liaison se ferme (morte, tuée, relancée) | elle revient au droit de Repos aussitôt (`command_changed`, cause `conduite_gone`) : personne ne commande, le relais et la voie passent comme en Repos ; ce qui a commencé va à son terme ; une requête en file d'un ancien détenteur est refusée à sa sortie (`no_command_right`) ; un décalage de vitesse de Cyclops est annulé (cause `command`) | — |
| **elle se fige** : sa connexion reste ouverte | elle garde le droit en vigueur : rien ne lui dit qu'il ne vaut plus. **L'arrêt passe toujours** : l'utilisateur garde la raquette pour arrêter le tube | le superviseur la tue à la fin de sa période (contrat du superviseur § 6) : sa connexion se ferme, c'est la ligne au-dessus. Le droit figé dure donc au plus sa période de signe de vie [I : le superviseur borne déjà ce temps ; un bail du droit, que la conduite renouvellerait, ne le bornerait mieux qu'avec une période plus courte que la sienne, au prix d'une requête de plus par période ; § 11] |
| **elle redémarre** | elle a déjà le droit de Repos (la ligne du haut) | elle démarre en **Repos**, génération 1, se connecte à la liaison et lui donne le droit de Repos avant toute autre chose ; ses clients voient une autre `instance` et repartent de l'état courant. Elle ne reprend aucun mode : un module qui tenait le sien le redemande |

[à écrire `conduite_partie_droit_de_repos`] [à écrire `conduite_relancee_repart_en_repos`]
[à écrire `operation_commencee_va_a_son_terme_droit_retire`].

### 8.4 Avant que la conduite ait parlé

**Au démarrage de la liaison, le droit est celui de Repos** (`command.source` : `default`) : personne
ne commande ; les trames du relais et de la voie passent comme en Repos ; tout ce que le droit couvre
est refusé (`no_command_right`), sauf l'arrêt et ce qui défait. Il en est de même après le départ de
la conduite (§ 8.3), et à travers un redémarrage de la liaison, qui ne garde aucun droit [I : un
droit gardé dans un fichier survivrait à la conduite qui l'a donné ; la règle 5 veut le contraire].

Conséquence : **sans conduite, aucun module de Cyclops ne commande la monture** — pas même la pose
d'un décalage de vitesse, qu'aujourd'hui tout client obtient : la liaison admet une requête sur son
nom, ses arguments, la session et la place dans la file, jamais sur le client qui la demande
(`4_Firmware/liaison/src/engine.rs:579-616`), et les gardes de `mount.set_rate_offset` sont ses
arguments, la session et H4 à H6 (`4_Firmware/liaison/src/engine/rate.rs:164-191`). Les suites de la
liaison qui posent un décalage le feront derrière un faux de la conduite (§ 11).
*Remplace « (`4_Firmware/liaison/src/ops.rs:6-10`) » : ces lignes décrivent la table des opérations
en général ; celles-ci prouvent l'absence de garde sur le client (constat du qualifier de #341).*

## 9. Les motifs

Ajoutés à la table unique (`cyclops_messages::Reason`, `4_Firmware/messages/src/reason.rs`) par le
ticket qui code, avec leur texte du HAT et leur phrase du panneau ; la table est la seule, et l'étude
E9 § 5.4 y renvoie (SOCK § 5) :
*Remplace « à reporter […] par l'architecte, comme ceux des autres contrats » : E9 § 5.4
n'est plus une table [A 2026-10-24].*

| Motif | Texte du HAT (proposé) | Phrase du panneau (proposée) | Où |
|---|---|---|---|
| `mode_busy` | « Mode / occupé » | « Cyclops est dans un autre mode : abandonnez-le d'abord. » | la conduite (§ 4.4) ; la liaison, pour `user_motion` (SOCK § 4.8) |
| `commissioning_needed` | « Mise en / service » | « La mise en service n'est pas faite : faites-la avant de caractériser. » | la conduite (ligne 2) |
| `not_allowed` | « Non / permis » | « Ce module n'a pas le droit de le demander. » | la conduite ; la liaison, pour `command.set` (SOCK § 4.8) |
| `no_command_right` | « Pas le / droit » | « Ce module ne commande pas la monture dans ce mode. » | la liaison (SOCK § 4.8) |
| `liaison_absent` | « Liaison / absente » | « La liaison ne répond pas : la monture n'est pas pilotée. » | la conduite (§ 6) |
| `board_changed` | « Carte / modifiée » | « La configuration de la carte a changé : la mesure recommence. » | la conduite (§ 6, ligne 15) |
| `push_to_handset_only` | « Push-to / raquette » | « Le push-to se commence à la raquette : Cyclops ne sait pas encore le commencer. » | la conduite (ligne 7) |

Ils servent tels quels : `push_to`, `wrong_step`, `bad_request`, `unknown_action`,
`incompatible_version`, `camera_absent`, `no_solve`, et les motifs de session et de Lecture seule de
la liaison (§ 6).

## 10. Les cadences et les paramètres

| Paramètre | Valeur | Ce qu'il règle |
|---|---|---|
| publication | 250 ms | l'état de la conduite (§ 3.1) |
| événements gardés | 256 | § 3.2 |
| signe de vie | `--heartbeat-ms`, et `--supervisor` | contrat du superviseur § 3 ; envoyé depuis sa boucle principale |
| `‹silence liaison›` | 1 s [I : quatre publications de la liaison, SOCK § 3.1] | la liaison dite absente (§ 6, § 7) |
| socket | `/run/cyclops/conduite.sock` | § 2.1 |
| la table des rôles | un fichier du déploiement (#334) | § 2.2 ; la même pour la liaison |

## 11. Ce que ce contrat ne décide pas

- **Les étapes intérieures de la caractérisation** (protocole, enregistrement, identification,
  proposition, essai en volatile, validation, enregistrement) : elles viennent avec son interface
  (`machine-etats.md` § 8). Ce contrat ne dit d'elle que ce qui touche le mode : qu'elle entre,
  qu'elle sort, qu'elle se dit suspendue, et ce qu'elle défait.
- **Ce que l'utilisateur voit de chaque mode**, à l'écran et au panneau : l'étude E9, mise à jour
  après la relecture (`machine-etats.md` § 8). Les textes du § 9 sont des propositions.
- **La garde photo de la tenue**, tenue par la façade PHD2 : elle vient avec elle (`machine-etats.md`
  § 5). Elle ne fait pas un mode, et ne change pas le droit.
- **La mise en service dans la liaison** : son opération (`mount.commission`), ses étapes, ce
  qu'elle publie de sa marche et de sa fin, ce que « la défaire » veut dire à l'abandon — l'arrêter
  entre deux étapes, sans rien réécrire —, et le détail de la lecture qui la dit faite — quelles
  trames, quelles valeurs, quand —, sont au contrat de la mise en service,
  `7_Docs/contrat-mise-en-service.md`. Ce contrat ne fixe que ceci : le droit `mount` à `liaison` la
  commence ; son retrait l'arrête entre deux étapes ; et `commissioning.done` est une **lecture de la
  carte**, que la liaison publie, vraie si la carte montre la mise en service faite, quel que soit
  l'outil qui l'a écrite — ni la trace d'une opération jouée par Cyclops, ni un marqueur posé par lui
  (§ 12, E4). La lecture vient à l'étape 3 de l'ordre (la première session de banc) ; l'opération qui
  écrit la mise en service, à l'étape 4, avec les opérations de réglage ; d'ici là, sur le banc, la
  carte se configure avec les outils de TeenAstro (architecture fonctionnelle § 12).
  *Remplace « et la lecture qui la dit faite (`commissioning.done`) viennent avec son contrat » :
  E4 est tranché ; seul le détail de la lecture reste au contrat de la mise en service.*
  *Remplace « son opération, ses étapes, ce qu'elle publie de sa marche et de sa fin, ce que « la
  défaire » veut dire à l'abandon, et le détail de la lecture qui la dit faite — quelles trames,
  quelles valeurs — viennent avec son contrat, à écrire » : il est écrit (#354) ; l'abandon n'y
  réécrit rien [A 2026-10-24, `machine-etats.md` § 9], ce que la case Mise en service de la ligne 6
  (« la défait ») ne dit pas encore (le contrat de la mise en service, § 9, É1).*
- **Les opérations de réglage de la carte** (architecture fonctionnelle § 3.6), et si le droit les
  couvre : leur contrat le dira, sous la règle 6 (aucune écriture durable en Service) et la règle 5
  (une valeur volatile revient à sa valeur enregistrée même si la caractérisation est morte — la
  restauration ne peut donc pas dépendre d'elle seule).
- **Les opérations de mouvement de la caractérisation et d'OPM** : elles entreront dans la table de
  la liaison sous la part `mount` du droit. [I] Une opération qui laisse la monture en mouvement
  au-delà de sa réponse dira, à son entrée, comment la liaison l'arrête quand son détenteur perd le
  droit (règle 4 : « un protocole s'arrête »).
- **Ce qui coupe les moteurs en Push-to** : aucune opération de la liaison ne le fait ; ce contrat ne
  dit du Push-to que le droit (personne, `user_motion` `push_to`), comment la carte y met et en
  sort (lignes 6a, 7a, 7b), et que son abandon finit le push-to par `:EMQ#` (ligne 6).
- **L'opération qui commence le push-to depuis l'interface** reste à écrire, avec 0001 au CT : il
  lui faut une cible posée, et avec 0001 elle coupe les moteurs. D'ici là, la ligne 7 refuse
  `mode.enter` `push_to`, et l'utilisateur le prend à la raquette [A 2026-10-24, E9]. **Ce que
  `:EMQ#` fait des moteurs avec 0001** : à venir avec 0001 au CT ; sans 0001, il ne fait que
  remettre `PushtoStatus` à `PT_OFF` (`Command_E.cpp:134-136`).
  *Remplace « ce contrat ne dit du Push-to que le droit » seul : E9 est tranché.*
- **Un bail sur le droit**, que la conduite renouvellerait : non retenu (§ 8.3) ; s'il le fallait, il
  s'ajouterait en version mineure.

**Ce que le code devra ajouter** (ce ticket n'en écrit aucun) :
- **la conduite**, son processus, sa table (§ 5) et ses tests contre un faux de la liaison et des faux
  de ses clients ;
- **dans la crate**, un module `conduite` à côté de `liaison` (son état, ses actions, ses événements),
  les motifs du § 9, et ce que SOCK § 4.8 ajoute à la liaison ;
- **dans la liaison**, SOCK § 4.8 : la lecture de l'uid à l'acceptation, la table des rôles,
  `command.set`, le droit jugé à l'arrivée et à la sortie de la file, le relais et la voie sous
  `user_motion`, les trames qui commencent le push-to sous la règle qu'elles en déduisent, `:EMQ#`
  toujours passé et l'opération `mount.end_push_to`, l'annulation du décalage de vitesse au
  changement de son détenteur ; et ses suites existantes du § 4.5 derrière un faux de la conduite.
  *Remplace « le relais et la voie sous `user_motion`, l'annulation » : E9 [A 2026-10-24].*

## 12. Écarts

Les cases et les décisions qui ne se traduisent pas telles quelles, ou qui contredisent une ligne
hors du périmètre de ce ticket. Chacun dit ses sources et ce que ce contrat a retenu en attendant.

- **E1 — Un mouvement de l'utilisateur pendant l'Initialisation.** `machine-etats.md` § 7 (ligne
  « un mouvement de l'utilisateur », colonne Initialisation) : « refusé (`mode_busy`), sauf l'arrêt »
  [A 2026-10-23]. CT § 13.3, proposition 13 : la voie refuse `move` pendant une procédure, « sauf à
  l'étape où la procédure attend un centrage de l'utilisateur » [arbitrée par l'humain, 2026-10-17] ;
  la note d'architecture (« La liaison ne demande rien au pointage pour se protéger », Q4) en fait le
  bail de centrage, que SOCK § 10.7 annonce pour 1d. **Tranché** [A 2026-10-24, `machine-etats.md`
  § 9] : pendant le bail de centrage de l'Initialisation, **un mouvement à la main passe, d'où qu'il
  vienne** — le `move` de la voie comme le joystick de la raquette relayé ; les gestes qui mènent
  ailleurs restent refusés (ligne 13) ; l'arrêt passe toujours. Motif de l'architecte : la
  proposition 13 laisse l'utilisateur centrer à cette étape, l'outil qu'il prend ne change ni le
  besoin ni le risque, et la procédure relit la position après le centrage. Le § 1 et la ligne 5 du
  § 5 le disent. Le bail n'existe pas encore : 1d l'écrira, et dira comment il se combine avec
  `user_motion` ; ce contrat n'en écrit pas le mécanisme.
  *Remplace « Retenu : […] le `move` de la voie passe en Initialisation ; le joystick de la
  raquette, que la proposition ne nomme pas, reste refusé […] À trancher par l'architecte : la
  raquette pendant un centrage » : l'architecte a tranché, la raquette passe aussi.*
- **E2 — « Le propriétaire du mode redémarre ».** La règle 5 nomme « le propriétaire du mode » ; le
  § 6 de la machine, la conduite (« un redémarrage de la conduite ramène en Repos ») ; la règle 5,
  aussi la caractérisation (« une caractérisation interrompue se refait ») ; la relecture #336 relève
  que la source de la case Initialisation (DG § 4.7) vise un redémarrage de la liaison. **Retenu** :
  les trois — la conduite (§ 8.3), le détenteur du mode (§ 8.2), la liaison en Mise en service (§ 7).
- **E3 — « Refusé ou suspendu par la liaison »** (ligne « un geste de la raquette qui mène
  ailleurs », Mise en service, Caractérisation, Initialisation). Le relais passant par la liaison, un
  geste de la raquette est refusé, jamais fait. **Retenu** : refusé (§ 5.1) ; « suspendu » ne vient
  que d'un geste qu'un autre client de la carte, hors du relais (son port USB), aurait fait : la carte
  le montre, et c'est la ligne 10 (Lecture seule) ou la ligne 15 qui suspend.
- **E4 — La mise en service faite, préalable à la Caractérisation.** `machine-etats.md` § 7 : « →
  Caractérisation, si la mise en service est faite ». Rien ne publie aujourd'hui que la mise en
  service est faite : son opération n'est écrite dans aucun contrat (§ 11). Et l'architecture
  fonctionnelle § 12 met la conduite et le mode Caractérisation à l'étape 3 (la première session de
  banc), sans la mise en service, et le réglage de la carte à l'étape 4. **Tranché** [A 2026-10-24,
  `machine-etats.md` § 9] : **« la mise en service faite » est un fait de la carte, que la liaison
  constate en la lisant**, quel que soit l'outil qui l'a écrite ; la précondition de la
  Caractérisation reste. `commissioning.done` est cette lecture, publiée par la liaison (§ 3.1) : ni
  la trace d'une opération jouée par Cyclops, ni un marqueur posé par lui. La lecture vient à
  l'étape 3 de l'ordre (la première session de banc), l'opération qui écrit la mise en service à
  l'étape 4, avec les opérations de réglage ; d'ici là, sur le banc, la carte se configure avec les
  outils de TeenAstro, et la première session de banc entre en Caractérisation dès que la liaison
  lit la carte configurée. Tant que la liaison ne publie pas cette lecture, `commissioning.done`
  vaut `unknown`, et la Caractérisation est refusée `commissioning_needed`. Le détail de la lecture
  — quels points, quelles trames, quelles valeurs, quand, et comment la conduite la lit — est au
  contrat de la mise en service (`7_Docs/contrat-mise-en-service.md` § 3).
  *Remplace « est au contrat de la mise en service, à écrire (§ 11) » : il est écrit (#354).*
  *Remplace « Retenu : la lettre de la table […] La première session de banc ne peut donc pas entrer
  en Caractérisation sans la mise en service. À trancher par l'architecte : la mise en service dans
  l'étape 3, ou la précondition levée pour le banc » : l'architecte a tranché, la mise en service
  faite se lit sur la carte.*
- **E5 — Le retournement `:MF#`.** La spec (§ La tenue) ne le classe pas ; CT § 13.2 dit qu'en alt-az
  il ne fait rien. Depuis #201, une monture équatoriale n'est plus refusée, et sur elle `:MF#` est un
  goto (`Command_M.cpp:78`). **Retenu** [I] : rangé avec les gestes qui mènent ailleurs (§ 5.1) —
  refusé dans les modes qui commandent, relayé en Repos et en Service, où CT § 13.2 dit que Cyclops
  n'en fait rien ; ce que la tenue fait d'un retournement en Service n'est pas à ce contrat.
- **E6 — La Réconciliation.** `machine-etats.md` § 7 (ligne 10) suspend le mode quand la liaison
  passe en Réconciliation. SOCK § 3.1 ne la publie pas : `session` ne connaît que `searching`,
  `identified`, `mute`, `unexpected_version`, et une réconciliation dure moins de `‹N échecs›`
  échanges (SOCK § 6). **Retenu** : la conduite ne voit pas la Réconciliation et n'en suspend aucun
  mode ; l'opération qu'elle interrompt rend `exchange_failed` à son module (SOCK § 4.4), et une
  réconciliation qui finit en perte de session suspend par `mount_mute`.
- **E7 — Ce qui dit encore « le pointage » du décalage de vitesse**, hors des passages de ce ticket
  (décision 1) : SOCK § 4.5, l. 367-369 (« ce que le pointage fait d'une relecture qui diffère »),
  l. 375 (« un pointage figé ou mort »), l. 416-418 (« le pointage ne la demande qu'à une action de
  l'utilisateur »), § 9, l. 905-907 (« un pointage qui se reconnecte ») ; la DG § 0, l. 119-124, et
  § 5.11. **Retenu** : la boucle, partout où ces lignes parlent de qui pose le décalage. **Reporté**
  (#344) : SOCK §§ 4.5, 4.6 et 9 ; la DG § 0, § 3.2 (`‹bail décalage›`), § 5.11, R13 (§ 6) et § 12 ;
  et le CT §§ 0, 4.9 et 6.4, qui disaient de même ; chaque ligne avec sa trace `*Remplace*`, et
  § 6 ci-dessus. « Le pointage » reste où il désigne le pointage : le sync, le goto de centrage, le
  grand écart, la cible et ses phases. Les noms de tests qui le disent encore
  (`deg_s84_pointage_relance_ne_renouvelle_pas`) ne changent pas : le code les porte. Ce que le
  pointage fait de sa cible quand la boucle seule est relancée (DG S83) vient avec leur interface, à
  écrire (architecture fonctionnelle § 5).
  *Remplace « ces lignes restent telles quelles, à reporter par le ticket qui code la boucle ou par
  un scribe » : elles sont reportées.*
- **E8 — Le relais dans les états de la session.** DG § 3.1, l. 418-431, ne se change ici qu'en ce
  que décide la décision 2. **Reporté** (#344) : la DG § 3 nomme ses six états les états de la
  session, tenus par la liaison, et renvoie aux modes du § 1 ; ses recoupements (`machine-etats.md`
  § 8) sont fermés — « deux signaux » pour trois listés, S27 rendu en Lecture seule comme la table
  des motifs, le push-to dit comme un seul fait vu de trois machines (sauf E9).
  *Remplace « ses états, dits de Cyclops, à renommer “états de la session”, et ses recoupements
  restent à un autre ticket » : ils sont reportés.*
- **E9 — Un push-to relu hors du mode Push-to.** Le mode Push-to est choisi par l'utilisateur, et
  n'est jamais suspendu (§§ 1, 6). Mais le push-to de la carte (octet 5 bit 2) se prend aussi à la
  raquette, un geste qui ne bouge pas le tube et passe dans tous les modes (§ 5.1, décision 2) ; il
  peut aussi rester sur la carte quand l'utilisateur quitte Push-to puis demande une cible. Relu, il
  fait tomber H6 (DG S16 ; la liaison le publie `broken`,
  `4_Firmware/liaison/src/engine.rs:1137-1160`), et le § 6 suspend alors Mise en service,
  Caractérisation, Initialisation ou Service avec le motif `hypothesis_broken` : un choix de
  l'utilisateur dit comme une hypothèse rompue. La tenue, elle, le dit `push_to` (DG S99). Le fermer
  demande un choix que ni `machine-etats.md` ni les décisions de #341 et du 2026-10-24 n'écrivent :
  suspendre par le motif `push_to` quand la Lecture seule vient
  du push-to relu ; passer en Push-to à la relecture, une transition que la table n'a pas ; ou
  refuser le push-to de la raquette hors de Push-to, contre la décision 2. Et ce que la tenue fait
  de sa cible gardée quand ce push-to n'est plus relu (DG S99 n'en dit pas la sortie) : reprendre la
  tenue, ou le grand écart, ramènerait le tube contre le geste de l'utilisateur ; la lâcher est un
  autre choix. **Tranché** [A 2026-10-24, `plans/machine-etats.md` § 9, E9 ; ses lignes au § 7] :
  **le push-to suit la carte**, la même règle quel que soit l'outil, comme pour E1.
  - Les trames qui commencent le push-to (`:EMS#`, `:EMA#`, `:EMU#`) rendent le tube à la main de
    l'utilisateur : elles déduisent leur règle de `user_motion` — refusées sous `mode_busy`, bail de
    centrage compris ; passées en Repos, en Service et en Push-to, où choisir un objet de plus est le
    geste courant (§ 5.1, ligne 6a). `:EMQ#` passe toujours : c'est ce qui défait. `:ECS#` et `:ED#`
    gardent leur classe.
  - Un push-to que la carte montre, d'où qu'il vienne, met la conduite en Push-to (ligne 7a) : le
    mode en cours finit comme son abandon, Service lâche sa cible et le dit ; **jamais une
    suspension** — à la reprise, le tube repartirait contre le geste de l'utilisateur. Le § 6 ne
    suspend plus pour lui ; `hypothesis_broken` reste pour H6 tombée par `:SXEO`.
  - Le mode Push-to dure tant que la carte le montre (ligne 7b) ; son abandon est toujours accepté,
    la liaison finit d'abord le push-to par `:EMQ#`, et la ligne 7a ramène en Push-to si la carte le
    montre encore (ligne 6) ; une cible y est refusée `push_to` (ligne 4).
  - L'interface ne commence pas de push-to tant que son opération n'est pas écrite (ligne 7 ; § 11).
  La DG (§ 3.1, « Le push-to » ; S16, S99), SOCK (§§ 4.8, 10) et le CT § 13.2 le disent.
  **Une lecture de la table** : la case Push-to de la ligne 7 reste « — » (accepté, `changed` faux,
  rien ne part), comme `machine-etats.md` § 7 l'écrit, alors que l'ordre de mission de #349 disait
  la demande « refusée dans tous les modes » ; ce contrat suit la table.
  *Remplace « Reste, en attendant : la table du § 6 telle quelle (`hypothesis_broken`) ; dans le
  mode Push-to, rien ne le présente comme une hypothèse rompue ni comme une panne ; la DG § 3.1
  (« Le push-to ») dit la vue des trois machines et ce cas. À trancher par l'architecte » :
  l'architecte a tranché.*
- **E10 — `:EMQ#` envoyé par la liaison, et le jeu fermé du CT.** La décision E9 fait envoyer
  `:EMQ#` par la liaison à l'abandon de Push-to (ligne 6 ; SOCK § 4.8, `mount.end_push_to`), sous
  la Lecture seule « H6 » que le push-to relu pose (DG S16). Or le CT range `:E…#` parmi les trames
  que Cyclops n'envoie jamais (§ 8, « push-to à codeurs, hors sujet »), ne l'a pas dans le jeu fermé
  de ses §§ 3 et 8, et ne l'a pas parmi les trois écritures qu'il permet sous une hypothèse fausse
  (§ 6.1, qui ne permet que de défaire ce que Cyclops a lui-même posé ; ici, c'est un geste de
  l'utilisateur que l'abandon défait). Ces paragraphes sont hors du périmètre de #349 (le CT § 13.2
  seul). **Retenu** : la décision, telle quelle, ici, dans SOCK § 4.8 et dans la DG § 3.1 (Lecture
  seule) ; `:EMQ#` n'a aucune garde sur la carte (`Command_E.cpp:134-136`). **Reste, en
  attendant** : l'entrée de `:EMQ#` au jeu fermé du CT (§§ 3, 6.1 et 8), à reporter avec 0001, qui
  dira ce que `:EMQ#` fait des moteurs ; `mount.end_push_to` ne se code pas avant ce report.
