# Contrat de la caméra et du solveur

**Date** : 2026-10-18
**Dernière révision** : 2026-10-24
**Statut** : actif — contrat entre trois processus de Cyclops : la caméra, qui publie les trames ;
le solveur, qui les résout et publie ses solutions ; le pointage, qui lit ces solutions. Aucun code
ne le tient encore : il précède celui d'E-2
**Référencé par** : `7_Docs/README.md`, `7_Docs/degradation-sync-teenastro.md`,
`7_Docs/contrat-socket-liaison.md`, `7_Docs/contrat-teenastro.md`
**Dérivé de** : les arbitrages de l'architecte du 2026-10-18 (ticket #177), marqués ici ; la note
d'architecture de l'atelier (`plans/architecture-processus.md` : le tableau des processus, I3, I6,
I7, et sa « Suite donnée à la relecture (#133) », Q1, Q2, Q5, Q8, m4, qui fait foi sur le corps de la
note) ; l'étude E10 de l'atelier (`etudes/E10-vrai-setup.md`, § 8.1, A1 à A4, et ses §§ 1.3, 1.4,
3.4, 3.5, 4.3) ; la note de mise en station de l'atelier (`plans/note-mise-en-station-eq.md` § 5,
point 1) ; le plan du démon (`plans/plan-demon.md`, « E-2 ») ; les mesures d'E-0 sur le Pi
(`essais/E-0/2026-10-18-resultats.md` de l'atelier) — tous tenus hors de ce dépôt ; dans ce dépôt,
la crate `4_Firmware/messages/`, `7_Docs/contrat-socket-liaison.md` (la forme d'un contrat de
socket), `4_Firmware/capture/` et `4_Firmware/solve/` tels que livrés, la documentation de
libcamera vendue avec `4_Firmware/vendor/libcamera/`, et la source de `tetra3` 0.14.0, la crate que
`4_Firmware/Cargo.lock` épingle (somme `e57785b7…`, l. 848-851)

## 0. Lire ce contrat

**Qui il lie.** Trois processus de Cyclops (architecture, « Les processus ») :
- **la caméra** possède le capteur et libcamera ; elle publie les trames ;
- **le solveur** possède tetra3 et ses bases ; il résout les trames d'une source, d'où qu'elles
  viennent, et publie ses solutions ;
- **le pointage** lit les solutions (points 2, 3 et 5 du plan du démon). Il n'est lié ici que comme
  lecteur : ce qu'il fait d'une solution est à la dégradation (`7_Docs/degradation-sync-teenastro.md`,
  « la dégradation ») et à l'étude E11.

Le HAT et la webapp (points 4 et 6) s'abonnent aux deux sockets comme le pointage ; le superviseur
(`7_Docs/contrat-superviseur.md`) lit leurs signes de vie. **Ni la caméra ni le solveur ne touchent la monture** : aucune
de leurs dégradations ne laisse la monture autrement qu'elle n'était.

**Les messages** sont ceux de la crate commune `cyclops-messages` (`4_Firmware/messages/`) : le
`hello` et sa version, les états en dernière valeur, les événements numérotés et « depuis n », les
requêtes et leurs réponses (toujours une), la table unique des motifs, le `heartbeat`, et la file
par client qui fait que publier n'attend jamais (`outbox`). **Ce contrat n'ajoute aucun second
protocole** : il en dit l'usage par la caméra et le solveur, comme `7_Docs/contrat-socket-liaison.md`
le dit pour la liaison. Les trames elles-mêmes ne passent pas dans les lignes JSON : seule leur
description y passe (§ 2.1).

**Ce que le code devra ajouter à la crate** (ce ticket ne la modifie pas) : un module de vocabulaire
par éditeur, `camera` et `solver`, à côté de `liaison` (son état, ses actions, ses événements, ses
résultats), et les deux motifs du § 7 dans `Reason`. C'est une version **mineure** du protocole
(`4_Firmware/messages/src/version.rs` : un champ, une action, une sorte d'événement, un motif) : la
`1.3`, si aucun autre ticket ne la prend avant.

**Marques.**
- Sans marque : lu dans la source citée.
- **[arbitrage de l'architecte, 2026-10-18]** : une décision du ticket #177, reprise telle quelle.
- **[A]**, **[H]** : une décision de l'architecte ou de l'humain, antérieure, à la source citée.
- **[D]** : déduit de ce qui a été lu ; le raisonnement est donné.
- **[I]** : un choix de ce contrat là où les sources laissent le comment ouvert ; son motif est
  donné. Le ticket qui code peut le contester, en le disant.
- **[E-2 Mn]** : une valeur que seule une mesure sur la carte tranchera ; le § 11 dit laquelle.
- **[à écrire `nom`]** : le test hôte que le ticket qui code devra écrire.

**Les instants** sont comptés sur `CLOCK_BOOTTIME`, en nanosecondes, champs `…_ns` : l'horloge
commune aux processus (architecture, « Les frontières » ; I3), celle de l'horodatage capteur de
libcamera (§ 2.4) et celle sur laquelle la liaison date ses lectures `:GXAS#`
(`4_Firmware/liaison/src/wire.rs`, `boottime` ; `read_at_ns`, la fin de la réponse,
`4_Firmware/messages/src/liaison.rs`, `MountReading`). Une trame venue d'une autre horloge le dit
(§ 2.4).

## 1. Les sockets et le répertoire des trames

| | Caméra | Solveur |
|---|---|---|
| Socket locale (Unix, en flux), un message par ligne, comme la liaison (`contrat-socket-liaison.md` § 1) | `/run/cyclops/camera.sock` (`--socket`) | `/run/cyclops/solver.sock` (`--socket`) |
| `peer` de son `hello` | `camera` | `solver` |
| Ce qu'elle lit | le capteur, par libcamera | la socket de sa source (`--source`, par défaut `/run/cyclops/camera.sock`), et les fichiers de trames qu'elle annonce |
| Ce qu'elle écrit | les fichiers de trames, sous `/dev/shm/cyclops/camera/` (`--frames`) | rien d'autre que sa socket |
| Signe de vie | `heartbeat` au superviseur (`--supervisor PATH`), § 6 | idem |

Les chemins sont des paramètres, rien n'est câblé : deux caméras, ou deux solveurs, tournent côte à
côte avec d'autres chemins (la même règle que la liaison multi-instance, note de mise en station
§ 5, point 2). La connexion, l'abonnement, « depuis n », les requêtes et les réponses suivent le
`contrat-socket-liaison.md` §§ 2 et 9, mot pour mot : le processus parle le premier, avec son
`instance` (l'instant de son démarrage) et ses actions ; une autre version majeure reçoit un
`goodbye` (`incompatible_version`) ; une requête avant le `hello` est refusée (`bad_request`) ; un
client qui retrouve la même `instance` redemande « depuis n », un client qui en trouve une autre
repart de l'état courant (architecture, Q2).

## 2. La trame (A1)

### 2.1 Le transport : une copie, jamais un tampon prêté

**[arbitrage de l'architecte, 2026-10-18]** (architecture, I6) :
- **Le transport des trames est une copie, jamais un tampon prêté.** Une trame IMX296 fait
  1 984 512 octets (1824 × 1088 : `data_bytes` des trames d'E-0), environ 2 Mo. À 1 image/s, sa
  copie est négligeable sur le Zero 2 W ; le chiffre est à vérifier : **[E-2 M1]**.
- Un tampon prêté imposerait une voie de retour du solveur vers la caméra (la caméra remet ses
  tampons en file, `4_Firmware/capture/src/camera.rs:266-281`), et lierait la caméra au rythme du
  solveur. La copie ne le fait pas.
- Les trames ne passent pas dans les lignes JSON de `cyclops-messages` ; seule leur description y
  passe.

**Le comment** [I] :
1. **Un fichier par trame**, sous le répertoire des trames (`/dev/shm/cyclops/camera/`, un `tmpfs` :
   en mémoire, jamais sur la carte SD ; l'image `shc` y écrit déjà les trames de la vue caméra,
   `4_Firmware/image/br2-external/package/camview-bench/S60camview-bench:26`). Son nom porte
   l'instance de la caméra et le numéro de la trame, `<instance>-<numéro>.frame` : deux lancements
   ne se mêlent jamais.
2. **Le fichier ne contient que les octets de la trame**, tels que la source les livre, `bytes`
   octets ; tout ce qui les décrit est dans la description (§ 2.2). Aucun en-tête de fichier, donc
   aucun second format à tenir à côté de la description.
3. **Écriture atomique** (Q5) : dans `<nom>.part`, puis renommé. Un lecteur n'ouvre jamais une trame
   à moitié écrite (la règle du `.part` de `4_Firmware/capture/FORMAT.md:27-28`). Le `fsync` de Q5
   est omis : sur un `tmpfs`, il ne rend rien plus durable [I].
4. **Annoncée par l'état** : une fois le renommage fait, la caméra publie son état, dont le champ
   `last_frame` est la description de cette trame, avec le chemin de son fichier (§ 3.2).
   **C'est le lecteur qui garde la plus récente, pas la crate.** La file d'un client
   (`cyclops_messages::outbox`) ne remplace un état que tant qu'il attend dans la file, pas encore
   commencé (`4_Firmware/messages/src/outbox.rs:102-118`) ; or chaque envoi écrit dans la socket non
   bloquante tout ce qu'elle accepte (`outbox.rs:144-164`), et un état n'attend dans la file qu'une
   fois le tampon de la socket plein, côté noyau. Un abonné qui ne lit pas pendant une résolution de
   5 s trouve donc, à sa sortie, tous les états publiés entre-temps (environ 25 : un toutes les
   250 ms, plus un par trame, § 3.2), qui tiennent dans ce tampon : **un arriéré**. Le lecteur lit
   alors tout ce que sa connexion a reçu, sans attendre, et ne garde que le dernier `last_frame`
   (§ 4.2). La file de la caméra ne fait que **borner sa mémoire** : un abonné qui ne lit plus du
   tout remplit le tampon du noyau, puis ses états se remplacent dans la file au lieu de s'y
   accumuler. L'arbitrage 2 (§ 3.1) ne change pas : la caméra n'attend jamais, et les trames sautées
   se comptent, chez le lecteur.
5. **La caméra garde les `‹trames gardées›` derniers fichiers** (2, § 8) et efface les plus anciens,
   sans regarder qui lit. Un lecteur qui a ouvert un fichier le lit jusqu'au bout même effacé : le
   noyau garde son contenu tant qu'il est ouvert. Un lecteur qui arrive après l'effacement trouve le
   fichier absent, compte la trame perdue (`gone`, § 4.7) et attend l'annonce suivante. **Rien ne
   revient du lecteur vers la caméra.**
6. **La mémoire est bornée** : au plus `‹trames gardées›` fichiers, plus celui qui s'écrit, plus un
   par lecteur qui le tient encore ouvert après son effacement. Un lecteur lit une trame entière,
   puis la ferme (le solveur la recopie de toute façon en une image `f32`,
   `4_Firmware/solve/src/image.rs`).

Pourquoi l'état et non un événement : un événement par trame chasserait les 256 événements gardés
en quatre minutes à 1 image/s, la raison pour laquelle la liaison ne publie pas chaque pose de son
décalage de vitesse (`contrat-socket-liaison.md` § 4.5, `rate_offset_set`) ; et un événement se
rattrape « depuis n », ce qui n'a pas de sens pour une trame dont le fichier est effacé [I].

Le coût : la copie du tampon de libcamera dans le fichier, une par trame, côté caméra ; le solveur
lit le fichier sans copie de plus s'il le projette en mémoire. **[E-2 M1]** la mesure.

### 2.2 La description d'une trame

La description est un objet JSON, le champ `last_frame` de l'état de la caméra. **Aucun nom propre à
libcamera n'y est un champ obligatoire** (E10, A1) : ce que libcamera nomme va dans `native`,
facultatif, que le solveur ne lit pas.

| Champ | Obligatoire | Ce qu'il dit |
|---|---|---|
| `number` | oui | le numéro de la trame, de 1, de un en un pour chaque trame **publiée** par ce lancement de la source |
| `source` | oui | l'identité de la source (§ 2.5) : `publisher`, `instance`, `backend`, `device`, `sensor` |
| `couple` | oui | le couple (objectif, capteur) (§ 2.5) |
| `file` | oui | `path`, le fichier de la trame ; `bytes`, sa longueur |
| `geometry` | oui | `width`, `height` en pixels du capteur ; `stride`, les octets d'un début de ligne au suivant |
| `pixels` | oui | la disposition des pixels (§ 2.3) |
| `orientation` | oui | `as_read` : la grille telle que le capteur la lit, première ligne du fichier = première ligne lue, aucune rotation ni miroir appliqués. D'autres valeurs s'ajouteront avec une source qui en applique |
| `exposure` | oui | la date de la pose : son horloge, son début, sa fin, leur incertitude, leur base (§ 2.4) ; `duration_us`, la durée appliquée |
| `gain` | non | `analogue`, le gain analogique appliqué, quand la source le connaît |
| `mode` | oui | le mode du capteur en vigueur (§ 3.4) : `name`, `width`, `height`, `bits`, `binning` |
| `sensor_sequence` | non | le compteur de trames du capteur, quand la source en a un : un trou entre deux trames successives dit des trames que le capteur a faites et que la source n'a pas livrées (§ 11, [E-2 M7]) |
| `native` | non | ce que la source nomme dans son propre vocabulaire : pour libcamera, `pixel_format` (`R10_CSI2P`), `version`, `camera_id` |

Une trame de l'IMX296, telle qu'E-0 l'aurait décrite (le premier run à 1 s de pose ; l'instance et le
chemin sont inventés pour l'exemple, les autres valeurs sont celles d'E-0) :

```json
{
  "number": 3,
  "source": {"publisher": "camera", "instance": 1926000000000, "backend": "libcamera",
             "device": "/base/soc/i2c0mux/i2c@1/imx296@1a", "sensor": "imx296"},
  "couple": "imx296-16mm",
  "file": {"path": "/dev/shm/cyclops/camera/1926000000000-3.frame", "bytes": 1984512},
  "geometry": {"width": 1456, "height": 1088, "stride": 1824},
  "pixels": {"layout": "csi2_packed", "bits": 10, "mosaic": "mono"},
  "orientation": "as_read",
  "exposure": {"clock": "boottime", "start_ns": 1928325925000, "end_ns": 1929325924000,
               "uncertainty_ns": 999999000, "basis": "documented", "rows": "global",
               "duration_us": 999999},
  "gain": {"analogue": 7.943282},
  "mode": {"name": "full", "width": 1456, "height": 1088, "bits": 10, "binning": "1x1"},
  "sensor_sequence": 2,
  "native": {"libcamera": {"pixel_format": "R10_CSI2P", "version": "v0.7.2+rpt20261009",
                           "camera_id": "/base/soc/i2c0mux/i2c@1/imx296@1a"}}
}
```

Un champ qu'un lecteur ne connaît pas est ignoré (`cyclops-messages`, « What stays open ») : une
source nouvelle ajoute ses champs sans changer les lecteurs.

### 2.3 La disposition des pixels : une énumération ouverte

`pixels` dit comment lire les octets du fichier, ligne par ligne, chaque ligne commençant à
`stride × ligne` :

| `layout` | `bits` | `mosaic` | Ce que c'est | Qui la livre |
|---|---|---|---|---|
| `csi2_packed` | 10 | `mono` | quatre pixels dans cinq octets : quatre octets des bits 9..2, puis un octet des quatre paires de bits 1..0, pixel 0 dans les bits bas (`4_Firmware/capture/FORMAT.md:93-101`) | l'IMX296 monochrome (`R10_CSI2P`, son seul format, E-0) |
| `csi2_packed` | 12 | `mono` ou `bayer` | deux pixels dans trois octets (`FORMAT.md:58-66`) | l'IMX477 (`SRGGB12_CSI2P`), en `bayer` |
| `csi2_packed` | 10 | `bayer` | comme la ligne 1 | l'IMX477 en mode 10 bits, l'IMX296 couleur |
| `unpacked_le16` | 8 à 16 | `mono` ou `bayer` | un pixel par mot de 16 bits, petit-boutiste, `bits` bits significatifs dans les bits bas | **personne aujourd'hui** : la place d'une caméra INDI (un FITS 16 bits, E10 § 3.4) |

- **`mosaic: "bayer"` porte son motif**, `pattern` : `RGGB`, `GRBG`, `GBRG` ou `BGGR`, l'ordre des
  deux premières lignes à partir du premier pixel de la grille `as_read` (l'ordre suit les
  retournements du capteur, `FORMAT.md:58`). `mono` n'en a pas.
- **Ouverte** : un `layout`, un `mosaic` ou un `pattern` qu'un lecteur ne connaît pas fait de la
  trame une trame qu'il ne lit pas ; pour le solveur, un échec `image` de la résolution (§ 4.4), pas
  une erreur du protocole.
- **La correspondance avec libcamera** est le travail de la caméra, pas du lecteur : `R10_CSI2P` →
  `csi2_packed`, 10, `mono` ; `SRGGB12_CSI2P` → `csi2_packed`, 12, `bayer`, `RGGB` ; et ainsi des
  huit formats Bayer et deux formats monochromes que le solveur lit aujourd'hui
  (`4_Firmware/solve/src/image.rs:60-79`). Le nom de libcamera reste dans `native.libcamera`.
- **Ce que le contrat ne propose pas** : un mode binné de l'IMX296, qui n'en a pas (`--mode bin2x2`
  y est refusé, `the IMX296 has no 2x2 binned mode`, E-0). `binning` dans `mode` est celui du capteur
  en vigueur, `1x1` pour l'IMX296 (§ 3.4).

### 2.4 La date d'une trame : le début et la fin de la pose, et leur horloge

**[arbitrage de l'architecte, 2026-10-18]** La date d'une trame dit le début **et** la fin de sa
pose, et son horloge. Le sync de la monture exige des lectures `:GXAS#` qui **encadrent** la pose,
et c'est **la liaison qui en juge** [arbitrage de l'architecte, 2026-10-18, E12-2] : le pointage lui
passe la fenêtre de pose de la trame résolue (`clock`, `start_ns`, `end_ns`, `uncertainty_ns`), et
elle la compare à son historique de lectures, datées sur `CLOCK_BOOTTIME` à l'envoi et à la
réception (la dégradation, § 4.2, P10 ; `7_Docs/contrat-socket-liaison.md` § 4.6) ; « une
résolution dont la pose n'est pas encadrée ne sert pas au sync ». C'est le point de ce contrat qui
pèse le plus sur la suite : le sync (point 3, étude E12, #170) en dépend.

**Les champs** (`exposure`) :

| Champ | Ce qu'il dit |
|---|---|
| `clock` | l'horloge des instants : `boottime` (le `CLOCK_BOOTTIME` du Pi qui porte la caméra) ; énumération ouverte : `utc_remote` pour l'horloge UTC d'une autre machine (le `DATE-OBS` d'INDI, E10 § 1.2), d'autres viendront |
| `start_ns` | le début de la pose : le premier instant où une ligne de la trame reçoit de la lumière |
| `end_ns` | la fin de la pose : le dernier instant où une ligne de la trame en reçoit |
| `uncertainty_ns` | de combien chacune des deux bornes peut être fausse, de part et d'autre ; l'intervalle `[start_ns − uncertainty_ns, end_ns + uncertainty_ns]` contient toute la pose |
| `basis` | ce sur quoi les bornes reposent : `documented` (la documentation de libcamera, non vérifiée sur la carte), `measured` (vérifiée par [E-2 M5], avec la mesure citée) |
| `rows` | `global` : toutes les lignes posent ensemble ; `rolling` : chaque ligne commence après la précédente, `skew_ns` dit l'écart du début de la première ligne à celui de la dernière ; `unknown` |
| `duration_us` | la durée de pose appliquée à cette trame |

**Les deux bornes valent pour toute la trame.** `start_ns` et `end_ns` enveloppent toutes les lignes
: c'est ce qui permet à la liaison de juger l'encadrement sur la trame entière, sans savoir quelle
ligne porte quelle étoile.

**Comment la caméra les établit sur libcamera** :
- **Le début** est l'horodatage capteur, `SensorTimestamp` : « The time when the first row of the
  image sensor active array is exposed. […] since the system boot time, as defined by the
  Linux-specific CLOCK_BOOTTIME clock id » (`4_Firmware/vendor/libcamera/versioned_files/0.7.0/
  control_ids_core.yaml:780-791`). La capture le relit ainsi (`FORMAT.md:39` ;
  `4_Firmware/capture/src/settings.rs:362-363`) et refuse une trame sans lui ou à zéro (`settings.rs:
  340-369`). E-0 l'a vu non nul et croissant sur chaque trame.
- **La durée** est l'`ExposureTime` des métadonnées de la trame : « When reported in metadata, this
  control indicates what exposure time was used for the current frame » (`control_ids_core.yaml:
  208-225`), en microsecondes ; la capture le relit pour chaque trame (`camera.rs:423-436`). E-0 :
  999 999 µs pour 1 000 000 demandées, 99 999 pour 100 000.
- **Le décalage des lignes.** Sur un capteur à obturateur roulant, la ligne `r` commence sa pose
  après la première ; libcamera nomme l'écart entre la première et la dernière
  `SensorRollingShutterSkew` (`control_ids_draft.yaml:105-110`), un contrôle **brouillon** : que le
  pipeline du Raspberry Pi le rapporte pour l'IMX296 ou l'IMX477 n'est établi par aucune source lue
  → [E-2 M8]. **L'IMX296** est le capteur de la caméra que Raspberry Pi vend sous le nom de « Global
  Shutter camera » (`settings.rs:187`) [D : le nom dit un obturateur global ; la fiche de Sony n'est
  pas dans le dépôt] : `rows: "global"`, aucun décalage, à confirmer par [E-2 M8]. L'IMX477 est
  `rolling` [D], son décalage à mesurer le jour où il sert.
- **La fin** est donc, pour toute la trame : **`end_ns = start_ns + skew_ns + duration_us × 1000`**,
  `skew_ns` = 0 pour `global`. Pour `unknown`, la caméra prend `skew_ns` = la durée d'une trame
  moins la pose (la lecture ne peut pas durer plus que la trame) [I].

**Ce que les sources lues ne tranchent pas** [E-2 M5], et que ce contrat ne devine pas :
- **que l'horodatage de libcamera soit, sur le pipeline du Raspberry Pi, le début de la pose comme
  la documentation le dit**, plutôt que l'instant où le récepteur CSI-2 voit commencer la trame
  (le début de la *lecture*, donc la fin de la pose de la première ligne). Le code du pipeline n'est
  pas dans le dépôt, et les écarts entre trames d'E-0 ne le départagent pas : à pose constante, les
  deux hypothèses donnent les mêmes écarts ;
- **la résolution de l'horodatage** : toutes les valeurs d'E-0 sont des multiples de 1 000 ns
  (`essais/E-0/2026-10-18-captures.txt` de l'atelier) — la microseconde, à confirmer ;
- **le décalage des lignes** de l'IMX296 (ci-dessus).

**La règle tant que [E-2 M5] n'a pas tranché** [I] : `basis: "documented"`, et **`uncertainty_ns` =
la durée de la pose**. L'intervalle `[start_ns − pose, end_ns + pose]` contient alors la pose dans les
deux hypothèses (horodatage au début de la pose, ou au début de la lecture) : un sync qui s'y tient
n'encadre jamais à faux, au prix d'une fenêtre plus large d'une pose de chaque côté. Après la mesure,
la caméra publie `basis: "measured"` et l'incertitude mesurée ; aucun lecteur ne change. Le
pointage lit `uncertainty_ns`, jamais une constante qu'il supposerait.

**L'âge d'une trame**, et donc d'une solution, **se compte depuis la fin de la pose au plus tôt** :
**`âge = maintenant − (end_ns − uncertainty_ns)`**, sur `CLOCK_BOOTTIME` [arbitrage de
l'architecte, 2026-10-18, sur la réponse de l'humain ; précisé le 2026-10-23]. **C'est la seule
définition, pour tous les usages** : G3 et `‹âge max›` du sync et d'OPM, `‹âge max tenue›`, C05
(§ 9) et l'âge publié d'une solution la suivent (la dégradation, G3, § 3.2, renvoie ici). Il n'y a
plus d'« horodatage capteur » sans autre précision.
- **Pourquoi cette borne-là.** C'est une garde de sûreté : la borne la plus tôt de la fin donne
  l'âge le plus grand, donc le refus quand on doute. Pendant la pose, l'immobilité de la monture est
  vérifiée par la liaison sur toute la fenêtre d'encadrement (la dégradation, P10) : l'âge borne ce
  qui suit.
- **Tant que `basis` vaut `documented`**, `uncertainty_ns` vaut la durée de la pose (ci-dessus), et
  l'âge retombe à peu près sur `start_ns`, pose comprise. **Quand `basis` vaudra `measured`**,
  l'incertitude mesurée remplacera la pose, et l'âge cessera de dépendre de la durée de pose, qui est
  adaptative (de 100 ms jusqu'à assez d'étoiles) [H, 2026-10-18]. Aucun lecteur ne change à ce
  moment-là : **c'est voulu**. Un lecteur ne remplace pas `uncertainty_ns` par une constante, et ne
  compte pas depuis `end_ns` seul.

Une trame dont l'horloge n'est pas `boottime` n'a pas d'âge comparable sans connaître l'écart des
deux horloges : elle ne sert pas au sync, dont l'encadrement exige les dates de la liaison [D] ;
elle reste résoluble.

### 2.5 La source et le couple (objectif, capteur)

- **`source`** dit d'où vient la trame, sans que le solveur ait à le savoir pour la résoudre :
  `publisher` (le `peer` du `hello` de la source : `camera`), `instance` (son `hello`), `backend`
  (`libcamera` ; énumération ouverte : `indi`, `files`, E10 § 1.4), `device` (pour libcamera, l'id
  de la caméra, `FORMAT.md:35`), `sensor` (le modèle, `imx296`, `imx477` : `properties::Model`,
  `FORMAT.md:34`). Le modèle ne dit pas si un IMX296 est monochrome ou couleur
  (`settings.rs:178-182`) : c'est `pixels.mosaic` qui le dit.
- **`couple`** est l'identifiant du couple (objectif, capteur) : `imx296-16mm` aujourd'hui, le nom de
  la base que les images construisent pour ce couple (`4_Firmware/image/README.md:289-293`).
  libcamera ne connaît pas l'objectif : **le couple est un paramètre de lancement de la caméra**
  (`--couple`), publié dans son état et recopié dans chaque trame. Au démarrage, la caméra vérifie que
  le capteur que nomme son couple est celui qu'elle a détecté ; sinon elle ne publie aucune trame,
  et le dit (§ 3.2, `error`) [I : une base choisie pour le mauvais capteur résoudrait à faux ou pas
  du tout].
- C'est par le couple que le solveur choisit sa base (§ 4.3, A4).

### 2.6 Ce qui change par rapport à `.cyraw`

`.cyraw` (`4_Firmware/capture/FORMAT.md`) reste le format de **fichier** de `cyclops-capture` et la
porte d'entrée de `cyclops-solve` ; ce contrat ne le change pas. La description du § 2.2 en reprend
le contenu, sauf :
- `pixel_format`, `camera_model`, `camera_id`, `libcamera_version`, noms de libcamera et champs
  obligatoires de `.cyraw` (`FORMAT.md:34-40`), passent dans `native` ou deviennent `pixels`,
  `source` ;
- la date porte son horloge, sa fin et son incertitude, que `.cyraw` ne porte pas (sa seule date est
  `sensor_timestamp_ns`) ;
- le couple est nouveau ;
- `requested_*` n'y est pas : ce qui a été demandé est dans l'état de la caméra (§ 3.2), ce qui a été
  appliqué dans chaque trame.

## 3. La caméra

### 3.1 Elle n'attend jamais le solveur

**[arbitrage de l'architecte, 2026-10-18]** **La caméra n'attend jamais le solveur.** Un solveur lent
perd des trames et prend la plus récente. Ce qu'il a sauté se compte et se publie. C'est « publier
n'attend jamais » (`cyclops-messages`, `outbox`), appliqué aux trames.

- La caméra écrit chaque trame que libcamera lui rend, la publie, efface les plus anciennes
  (§ 2.1), et remet le tampon en file aussitôt. Elle ne sait pas qui lit, ni s'il a lu.
- **Qui compte quoi** : la caméra compte ce qu'**elle** n'a pas livré (`frames.sensor_gaps`, les
  trous du compteur du capteur ; `frames.errors`, les trames rendues en erreur) ; le solveur compte
  ce qu'**il** a sauté (§ 4.2). Personne d'autre ne peut le savoir.
- **Sa boucle** : libcamera rend les requêtes finies par un canal (`camera.rs:24, 270`) ; la boucle
  de la caméra l'attend au plus une tranche de service (§ 8), entre deux tranches elle sert sa
  socket et bat son signe de vie. Une pose longue n'immobilise pas la boucle : la pose se fait dans
  le capteur, pas dans la boucle.
- **La cadence.** Une trame par `‹période trames›` (1 s, la cadence de la spec : 1 image/s), même
  pour une pose plus courte : la caméra demande à libcamera une durée de trame de
  `max(pose, ‹période trames›)` (`FrameDurationLimits` : « A fixed frame duration is achieved by
  setting the minimum and maximum values to be the same », `control_ids_core.yaml:730-760`) [I : sans
  elle, une pose de 100 ms ferait dix trames par seconde, dix copies, dont le solveur jetterait
  neuf]. C'est un écart à la capture livrée, qui demande `[pose, pose + marge]`
  (`settings.rs:556-571`) : § 10.

### 3.2 Son état (A2)

Un `state` toutes les `‹période état›` (250 ms), même sans changement — le signe de vie de la caméra
pour ses abonnés —, **et aussitôt après chaque trame** (§ 2.1, point 4). `seq` croît de un par
publication. `body` :

| Champ | Ce qu'il dit |
|---|---|
| `software` | sa version |
| `backend` | `libcamera` aujourd'hui (§ 2.5) |
| **`passive`** | **le drapeau actif/passif** (E10, A2) : `false`, Cyclops commande les poses ; `true`, il prend les trames d'un autre (le mode passif de la spec : un client INDI qui reçoit les poses de PHD2, E10 § 1.3). Le backend `libcamera` est toujours actif. **En passif, `camera.set` est refusé**, motif `camera_passive` (§ 3.5) : écrire une propriété de la caméra d'un autre casserait ce qu'il fait (E10 § 1.3, conditions 1 et 2) |
| `camera` | `present` (vrai, faux), `state` (`searching` : aucune caméra depuis le démarrage, `running`, `stalled` : elle ne livre plus, § 9 C02, `lost` : elle a disparu, `refused` : le couple ne nomme pas son capteur), `sensor`, `device`, et ce que libcamera en dit d'utile aux lecteurs (`native` : la rotation, la taille des cellules ; E-0 : `Rotation = 180`, `UnitCellSize = 3450x3450`) |
| `couple` | le couple de son lancement (§ 2.5) |
| `modes` | les modes que le capteur offre (§ 3.4) |
| `settings` | `requested` : pose, gain, mode demandés, avec la requête qui les a demandés (`id`) ; `applied` : ceux de la dernière trame |
| `limits` | les bornes de la pose et du gain que libcamera annonce pour ce capteur, en vigueur pour `out_of_range` (§ 3.5) |
| `last_frame` | la description de la dernière trame publiée (§ 2.2), ou absent avant la première |
| `frames` | `published`, `sensor_gaps` (les trames manquantes dans le compteur du capteur), `errors` (les requêtes rendues en erreur), `last_at_ns` (le `start_ns` de la dernière) |
| `files` | le répertoire des trames, `kept` (§ 2.1), `write_errors`, et la dernière erreur d'écriture |
| `error` | la dernière erreur, en texte, et son instant |

### 3.3 Ses événements

Numérotés, gardés (`events_kept`, 256), écrits aussi sur sa sortie d'erreur, comme ceux de la
liaison (`contrat-socket-liaison.md` § 3.2). **Aucun par trame** (§ 2.1).

| `kind` | Quand | `body` |
|---|---|---|
| `camera_found` | une caméra est trouvée et configurée ; au démarrage, ou après une perte | `sensor`, `device`, `mode` |
| `camera_lost` | la caméra a disparu (débranchée, libcamera la retire) | `last_frame` (son `number`) |
| `camera_refused` | le couple ne nomme pas le capteur trouvé (§ 2.5) | `couple`, `sensor` |
| `stalled` | aucune trame depuis `‹silence capteur›` (§ 8), la caméra présente | `since_ns`, `last_frame` |
| `resumed` | une trame après `stalled` | `number`, `stalled_ns` |
| `sensor_gap` | un trou dans le compteur du capteur | `before`, `after`, `missing` |
| `settings_changed` | une trame est la première prise avec de nouveaux réglages | `id` (la requête), `number`, `applied` |
| `mode_changed` | le mode a changé (une reconfiguration de libcamera) | `from`, `to` |
| `frame_write_failed` | une trame n'a pas pu être écrite (répertoire plein, absent) ; dit une fois tant que la cause ne change pas | `error` |
| `loop_froze` | sa boucle n'a pas tourné pendant plus de `‹gel›` | `gap_ns` |
| `refused` | une requête refusée | `action`, `id`, `reason`, `detail` |

### 3.4 Ses actions : `camera.set`

**La caméra reçoit la pose, le gain et le mode** (architecture, tableau des processus ; Suite donnée,
m4). Une action, `camera.set`, ses trois arguments facultatifs, au moins un : un argument absent
garde sa valeur.

| `action` | Arguments | Résultat | Jugée sur |
|---|---|---|---|
| `camera.set` | `exposure_us` (entier, µs), `analogue_gain` (nombre), `mode` (un `name` de `modes`) | `requested`, `applied` (ceux de la trame qui juge), `match` (dans les tolérances du capteur, `settings.rs`, `Sensor::tolerances`) | **la relecture** (`readback`) : la première trame prise avec ces réglages, ou à défaut la dernière trame au bout de `‹attente réglage›` ; `judged_on` = (`number` de la trame, son `start_ns`) |

- **[arbitrage de l'architecte, 2026-10-18]** **La fenêtre ne fait pas partie des réglages de la
  caméra** (architecture, Suite donnée, « La mise au point » et m4). Le zoom de la mise au point se
  calcule par logiciel sur la trame entière (étude E9 § 3.2) ; il n'est pas l'objet de ce contrat.
- **`modes`** est l'énumération de ce que le capteur offre : pour chacun, `name`, `width`, `height`,
  `bits`, `binning`. L'IMX296 en a un, `full` (1456 × 1088, 10 bits, `1x1` : E-0). **L'énumération
  garde la place** d'un mode binné ou d'un mode à fenêtre pour un autre capteur — un champ `window`,
  un `binning` autre que `1x1` — sans que ce contrat les définisse : un lecteur qui ne les connaît
  pas les ignore.
- Un `mode` qui change reconfigure libcamera : pendant la reconfiguration, aucune trame ; la
  description dit le mode de chaque trame.
- La pose et le gain s'appliquent à une trame plus tardive que la requête : libcamera applique ses
  contrôles avec un retard de quelques trames [D : la capture les demande au démarrage pour les
  avoir dès la première trame, `camera.rs:285-310`]. La réponse attend donc la trame qui les porte,
  au plus `‹attente réglage›` ; la caméra n'attend rien pour autant : sa boucle tourne, la réponse
  part quand la trame arrive.

### 3.5 Ses refus

| Motif | Quand |
|---|---|
| `camera_passive` (nouveau, § 7) | la caméra est passive : elle ne commande aucune pose |
| `camera_absent` (existant) | aucune caméra : `searching`, `lost` ou `refused` |
| `out_of_range` (existant) | une pose ou un gain hors de `limits` ; un `mode` que `modes` n'offre pas (`detail` nomme les modes offerts : sur l'IMX296, `full` seul) |
| `bad_request`, `unknown_action`, `queue_full` | comme pour la liaison (`contrat-socket-liaison.md` § 4.4) |

## 4. Le solveur

### 4.1 Ce qu'il fait, sur un seul fil

Le solveur suit **une source** (`--source`, ou `solver.follow`, § 4.8) : une socket dont l'état porte
`last_frame` sous la forme du § 2.2. Il ne connaît pas la caméra : il résout des trames d'où qu'elles
viennent (architecture, « La caméra et le solveur, séparés »).

**Sa boucle, un seul fil** (architecture, « La supervision », « Les cœurs » ; aucun fil dans
`4_Firmware/solve/src/`) : lire ce que sa source a publié, prendre la trame la plus récente qu'il n'a
pas résolue, la résoudre sous `time_budget`, publier son résultat ; entre deux résolutions, servir sa
socket, publier son état, battre son signe de vie. **Pendant une résolution, il ne fait rien
d'autre** : c'est ce qui fixe ses deux signes de vie (§ 6).

### 4.2 La plus récente, et ce qu'il a sauté

- À la fin d'une résolution, sa connexion à la source porte **un arriéré** : tous les états que la
  caméra a publiés pendant qu'il résolvait (§ 2.1, point 4). Le solveur **lit tout ce qu'elle a
  reçu**, ligne à ligne, jusqu'à ce que la socket n'ait plus rien (sans attendre), et **ne garde que
  le dernier `last_frame`** : la trame annoncée la plus récente. Il la prend. Il ne traite jamais une
  annonce de l'arriéré : leurs fichiers sont pour la plupart déjà effacés (§ 2.1, point 5), et les
  compter `gone` mentirait.
- Il compte comme **sautées** (`frames.skipped`) les trames dont le numéro tombe entre la trame qu'il
  a prise précédemment (résolue ou perdue) et celle-ci, de la même instance : l'écart des numéros
  moins un. Le compte ne dépend donc pas du nombre d'annonces lues, ni de celles que la file de la
  caméra aurait remplacées.
- Le fichier d'une trame annoncée peut déjà être effacé (la caméra n'en garde que deux) : la trame
  est comptée **perdue** (`frames.gone`), et le solveur attend la suivante.
- **Une nouvelle instance de la source** (le `hello` après une reconnexion) : ses numéros repartent
  de 1. Le solveur ne compte pas de trames sautées à travers l'instance, et le dit
  (`source_restarted`).
- Ces compteurs sont dans son état (§ 4.6), jamais un événement par trame.

### 4.3 Le choix de la base (A4)

**Par le couple que porte la trame**, ou à défaut par celui de l'état de la source ; **jamais une base
unique câblée** au démarrage (E10 § 3.5, A4).
- Le solveur reçoit au lancement une **table des couples** (`--couples PATH`) : pour chaque couple,
  le fichier de sa base (vérifiée contre son record, comme aujourd'hui : `Solver::load`,
  `4_Firmware/solve/src/solver.rs:108-144`) et son **champ attendu** horizontal, en degrés. Pour
  `imx296-16mm` : la base de ce nom et 17,84° (`4_Firmware/image/README.md:289`).
- Il charge la base du couple de la trame à la première trame de ce couple, et la garde tant que les
  trames gardent ce couple ; une trame d'un autre couple la remplace. Une base se charge en 383 ms à
  froid (E-0, sans ciel, § 11 ; le chargement ne dépend pas du ciel, mais n'a été mesuré qu'une
  fois) : un changement de couple coûte une trame, au moins.
- **Une trame dont le couple n'est pas dans la table, ou dont la base est refusée** (absente, record
  différent), est un échec `no_database` de cette résolution (§ 4.4), avec le couple et la cause ;
  jamais une autre base à la place.
- Le record d'une base ne nomme pas son couple aujourd'hui (`4_Firmware/stardb/README.md`, « The
  record ») : la table des couples le fait. → **Q3** (§ 12).

### 4.4 La sortie d'une résolution (A3)

Le résultat d'une résolution est le champ `last` de l'état du solveur (§ 4.6), publié aussitôt la
résolution finie. **Aucun champ obligatoire propre à tetra3** (E10 § 4.4).

| Champ | Ce qu'il dit |
|---|---|
| `frame` | la trame résolue : `source` (`publisher`, `instance`), `number`, `couple`, et **sa date `exposure` reprise telle quelle** (§ 2.4), sans rien recalculer : une solution est datée par sa trame (`4_Firmware/solve/README.md:8-12`) |
| `algorithm` | `name` (`tetra3`), `version` (`0.14.0`) |
| `database` | `couple`, `file`, `sha256`, `band_deg` (min, max), `catalogue` (`package`, `version`), `epoch` (l'époque du mouvement propre) : tirés de son record |
| `expected_field` | le champ attendu employé : `horizontal_deg`, et sa convention (§ 4.5) ; `tolerance`, la porte de champ |
| `hint` | l'indice de position reçu (§ 4.8), s'il y en avait un, et `used` : vrai si l'algorithme s'en est servi |
| `accepted` | **l'acceptation, décidée dans le solveur** (§ 4.5, « L'acceptation ») : vrai si la solution passe toutes les conditions |
| `failure` | absent si `accepted` ; sinon `kind` et `detail` (ci-dessous) |
| `solution` | la solution complète (§ 4.5), présente si l'algorithme en a trouvé une, **acceptée ou rejetée** : un rejet la porte, comme aujourd'hui (`Rejected`, `outcome.rs:86-91`) |
| `quality` | la qualité **commune** : `stars_extracted`, `matched_stars` (obligatoires), `rmse_arcsec` et `pointing_sigma_arcsec` (facultatifs, de même sens pour tout algorithme qui les donne) |
| `by_algorithm` | la qualité **étiquetée par algorithme**, un objet par nom : `tetra3` : `false_match_probability`, `p90_arcsec`, `max_arcsec`. **`false_match_probability` devient étiquetée** (E10, A3) : aucun lecteur ne la lit comme un champ commun |
| `timing` | `extraction_ns`, `solve_ns` (absent si l'algorithme n'a pas tourné), `total_ns` ; `published_at_ns` |
| `skipped_before` | les trames sautées entre la résolution précédente et celle-ci (§ 4.2) |

**Les échecs** (`failure.kind`) : ceux d'aujourd'hui (`outcome.rs:60-92`, `Failure::kind`), plus trois :

| `kind` | Quand |
|---|---|
| `image` | la trame ne se lit pas : disposition inconnue (§ 2.3), longueur, pas de ligne, taille au-delà de la borne du solveur (`MAX_PIXELS`, `image.rs:53-58`) |
| `field_outside_database` | le champ attendu est hors de la bande de la base |
| `extraction` | l'extraction a refusé l'image |
| `timeout` | `time_budget` atteint, `detail` dit l'étape (`extraction`, `solve`) |
| `too_few_stars` | moins d'étoiles qu'un motif et sa vérification |
| `no_match` | l'algorithme a tout essayé, sans rien accepter |
| `solver_config` | l'algorithme a refusé sa configuration |
| `rejected` | une solution trouvée, rejetée par l'acceptation : `reasons`, chacune avec ses valeurs (§ 4.5) |
| **`external_program`** (nouveau) | un algorithme qui est un programme à part (ASTAP, E10 § 4.3) a échoué en tant que programme : code de sortie, signal, sortie illisible ; `detail` porte son texte |
| **`no_database`** (nouveau) | aucune base pour le couple de la trame, ou sa base refusée (§ 4.3) |
| **`frame_unreadable`** (nouveau) | le fichier annoncé existe mais ne se lit pas : plus court que `bytes`, erreur de lecture. Un fichier déjà effacé n'est pas un échec : il est compté `gone` (§ 4.2) |

### 4.5 La solution complète, sous une convention écrite

**[arbitrage de l'architecte, 2026-10-18]** **Le solveur publie la solution complète**, pas seulement
le centre : la correspondance pixel ↔ ciel — centre, roulis, échelle, miroir, et la distorsion si
elle est modélisée —, sous une convention écrite (A3 ; note de mise en station § 5, point 1). Un
client doit pouvoir calculer les coordonnées d'un pixel quelconque.

**Les pixels.** `(x, y)` : `x` la colonne, `y` la ligne, **de la trame telle que la source la décrit**
(`geometry`, grille `as_read`, § 2.2) — jamais de l'image réduite que le solveur a extraite. Le
centre du premier pixel du fichier est `(0, 0)` ; `x` croît le long d'une ligne, `y` d'une ligne à la
suivante (vers le bas de l'image). Le centre de la trame est `((width − 1)/2, (height − 1)/2)`, le
point que tetra3 prend pour origine de ses centroïdes (`tetra3` 0.14.0, `src/centroid_extraction/
ccl.rs:273-276`). Pour une trame `bayer`, le solveur résout l'image des superpixels 2 × 2
(`4_Firmware/solve/README.md:77-94`) : il ramène sa solution à la grille de la trame, `x_trame =
2 x_superpixel + ⌊width/2⌋ − 1/2` (soit `(width − 1)/2 + 2 x_superpixel` pour une largeur paire), et de
même pour `y` avec `height`, l'origine des superpixels étant le centre de leur propre image, et une
dernière colonne ou ligne impaire n'en faisant pas partie [D, de la construction du superpixel].

**Le ciel.** ICRS (J2000), en degrés, à l'époque du mouvement propre de la base (son record,
`epoch_proper_motion_year`) ; sans correction d'aberration : le solveur ne donne pas de vitesse
d'observateur à tetra3 (`SolveConfig::new` laisse `observer_velocity_km_s` à `None`, `tetra3`
0.14.0, `src/solver/mod.rs:493`).

**La projection** (`solution.wcs`) :

| Champ | Ce qu'il dit |
|---|---|
| `projection` | `tan` : gnomonique. Énumération ouverte |
| `reference_pixel` | `[x0, y0]`, le pixel de référence, dans la convention ci-dessus |
| `reference_sky` | `[α0, δ0]`, le point du ciel au pixel de référence, degrés |
| `cd` | la matrice `[[cd11, cd12], [cd21, cd22]]`, degrés par pixel |
| `distortion` | `null` : aucune distorsion modélisée. Sinon un objet étiqueté par son modèle : `{"model": "radial", "k1": …, "k2": …, "k3": …}`, `{"model": "polynomial", …}` (les deux de tetra3, `src/distortion/mod.rs:42-50`), appliqué aux pixels relatifs au pixel de référence avant `cd` |

**La correspondance**, sans distorsion :
1. du pixel au plan tangent : `[ξ ; η] = cd · [x − x0 ; y − y0]`, `ξ` vers l'**est** (l'ascension
   droite croissante), `η` vers le **nord**, en degrés, convertis en radians pour ce qui suit ;
2. du plan tangent au ciel (la projection gnomonique inverse autour de `(α0, δ0)`) :
   `α = α0 + atan2(ξ, cos δ0 − η sin δ0)`, `δ = atan2(sin δ0 + η cos δ0, √(ξ² + (cos δ0 − η sin δ0)²))`.

Et dans l'autre sens, `D = sin δ sin δ0 + cos δ cos δ0 cos(α − α0)` (un point de `D ≤ 0` est derrière
la caméra), `ξ = cos δ sin(α − α0) / D`, `η = (sin δ cos δ0 − cos δ sin δ0 cos(α − α0)) / D`, puis
`cd⁻¹`.

**Les grandeurs de la solution, définies par la projection** (elles sont aussi publiées, pour qui ne
veut pas refaire le calcul) :
- `center` : `[α, δ]` du centre de la trame. Aujourd'hui le pixel de référence est ce centre
  (tetra3 sans modèle calibré : `crpix` nul, `src/camera_model.rs:59-72`), et `center` =
  `reference_sky` ;
- `scale_arcsec_per_px` : `√|det cd|` × 3600 ;
- `field_deg` : le champ horizontal, comme aujourd'hui (`outcome.rs:25-26`) ;
- **`mirrored`** : `det cd < 0`. Une trame `as_read` vue du capteur, le nord en haut et l'est à gauche,
  donne `cd11 < 0`, `cd22 < 0`, `det cd > 0` : pas de miroir. C'est le `parity_flip` de tetra3
  (`src/solver/mod.rs:700-704`) ;
- **`roll_deg`** : l'angle de position, au centre, de la direction du haut de la trame (vers sa
  première ligne, `−y`), compté du nord par l'est, dans [0, 360) : `atan2(−cd12, −cd22)` en degrés,
  ramené dans [0, 360). C'est la convention du solveur livré (`outcome.rs:22-24` ; `solver.rs:
  320-352`). Le nord en haut : 0° ; le nord en bas : 180°.

**Le champ attendu** que le solveur reçoit (§ 4.8) suit la même convention : **horizontal**, la
largeur de la trame (`width`), en degrés (la convention de tetra3, `4_Firmware/solve/README.md:
156-158` ; ASTAP prend la hauteur, E10 § 4.2 : un solveur ASTAP convertit de son côté).

**Ce que le ticket qui code prouve** [à écrire `full_solution_maps_every_pixel`] : pour des trames
synthétiques (`4_Firmware/solve/src/synthetic.rs`), monochrome et Bayer, à plusieurs roulis et avec un
miroir, les coordonnées calculées d'un pixel par les seuls champs publiés, par les formules
ci-dessus, s'accordent avec `Solution::pixel_to_world` de tetra3 (`src/solver/mod.rs:758-768`)
à mieux qu'un centième de pixel, aux quatre coins et au centre.

**Ce que la solution complète ne dit pas** : où pointe le **tube**. Le décalage œil–tube est au
pointage, qui publie la position du tube (architecture, Q3).

**L'acceptation**, décidée dans le solveur (E10 § 4.3) : le lecteur reçoit `accepted`, et les motifs
d'un rejet ; il ne relit jamais un seuil propre à un algorithme. Les conditions d'aujourd'hui
(`4_Firmware/solve/README.md:147-163` ; `src/validity.rs:68-79`) deviennent :

| `reasons[].kind` | Commune | Ce qu'elle dit |
|---|---|---|
| `too_few_matches` | oui | moins d'étoiles appariées que le minimum (10) |
| `field_gate` | oui | le champ résolu hors de `attendu × (1 ± tolérance)` (0,05) |
| `tetra3.false_match_probability` | non, étiquetée | la probabilité de faux appariement pas sous le seuil (`1e-5`) |

Un indice de position (§ 4.8) **n'abaisse aucune condition** : tetra3 en suivi peut conclure sur
trois étoiles (`src/solver/mod.rs:438-440`), l'acceptation en exige toujours dix.

### 4.6 Son état

Un `state` toutes les `‹période état›` (250 ms) **entre deux résolutions**, et aussitôt après chacune.
Pendant une résolution, rien (§ 6). `body` :

| Champ | Ce qu'il dit |
|---|---|
| `software` | sa version |
| `algorithm` | `name`, `version` |
| `source` | ce qu'il suit : la socket, `connected`, l'`instance` de la source, et `status` : `no_source` (pas de connexion), `waiting` (connectée, la dernière trame plus jeune que `‹pas de trame›`), **`no_frame`** (connectée, aucune trame, ou la dernière plus vieille que `‹pas de trame›` : le « pas de trame » du tableau des processus) |
| `database` | la base chargée (comme au § 4.4), ou absente |
| `couples` | la table des couples (§ 4.3), avec le champ attendu en vigueur pour chacun |
| `hint` | l'indice en vigueur (§ 4.8) |
| `last` | **le résultat de la dernière résolution** (§ 4.4), accepté ou non |
| `last_accepted` | le dernier résultat accepté, en entier (le même objet), ou absent depuis le démarrage : ce que le HAT et le panneau montrent quand `last` est un échec |
| `frames` | `resolved`, `accepted`, `failed`, **`skipped`** (§ 4.2), `gone`, `last_received_ns` (l'instant où la dernière annonce est arrivée) |
| `params` | `time_budget_ns`, les seuils d'acceptation, `‹pas de trame›` |

Aucun champ ne dit « je résous la trame n » : pendant une résolution, rien n'est publié. C'est l'âge
de `last` qui renseigne l'abonné (§ 5 ; Q1).

### 4.7 Ses événements

**Aucun par résolution** (§ 2.1). Numérotés, gardés (256), écrits sur sa sortie d'erreur :

| `kind` | Quand | `body` |
|---|---|---|
| `source_connected` | la connexion à la source s'ouvre | `socket`, `instance` |
| `source_lost` | elle se ferme, ou la source se tait plus de `‹silence source›` | `socket`, `last_frame` |
| `source_restarted` | une autre `instance` de la source | `before`, `after` |
| `no_frame` | `source.status` passe à `no_frame` ; dit une fois | `since_ns`, `last_frame` |
| `frames_back` | une trame après `no_frame` | `number`, `gap_ns` |
| `database_loaded` | une base est chargée | `couple`, `file`, `sha256`, `load_ns` |
| `database_refused` | la base d'un couple est absente ou refusée ; dit une fois par couple et par cause | `couple`, `file`, `why` |
| `refused` | une requête refusée | `action`, `id`, `reason`, `detail` |

### 4.8 Ses actions

**Le solveur reçoit la source à suivre et le champ attendu** (architecture, tableau des processus),
et un indice de position facultatif (E10, A3). Une requête qui arrive pendant une résolution attend
sa fin : sa réponse part entre deux résolutions, avec `waited_ns` (§ 6, Q1).

| `action` | Arguments | Résultat | Jugée sur |
|---|---|---|---|
| `solver.follow` | `socket` : le chemin de la socket d'une source | `socket`, `connected` | la réponse |
| `solver.set_field` | `couple`, `horizontal_deg` (fini, > 0) | la table des couples à jour | la réponse |
| `solver.set_hint` | `ra_deg`, `dec_deg`, `radius_deg`, `roll_deg` (facultatif), `until_ns` : l'indice vaut pour les trames dont `start_ns` est avant `until_ns` ; ou `null`, qui l'efface | l'indice en vigueur | la réponse |

- **`solver.set_field`** remplace le champ attendu d'un couple de la table (une focale mesurée qui
  diffère de son marquage) ; la porte de champ s'y applique. Un champ hors de la bande de la base du
  couple est refusé (`out_of_range`) : il ferait échouer chaque trame en `field_outside_database`.
- **`solver.set_hint`** : un indice facultatif, qu'un algorithme peut ignorer (`hint.used` faux dans
  le résultat). tetra3 0.14.0 en a l'usage : son mode suivi part d'une attitude donnée et d'une
  incertitude, et retombe sur la recherche aveugle si l'indice ne mène à rien
  (`attitude_hint`, `hint_uncertainty_rad`, `strict_hint` : `src/solver/mod.rs:424-461`) ; E10 § 4.3
  le croyait sans indice. Un indice sans roulis ne fait pas une attitude : le solveur l'ignore alors
  pour tetra3 [D]. Que le solveur s'en serve, et quand, est → **Q4**.

### 4.9 Ses refus

| Motif | Quand |
|---|---|
| `no_database` (nouveau, § 7) | `solver.set_field` pour un couple que la table n'a pas, ou dont la base est refusée |
| `out_of_range` (existant) | un champ hors de la bande de la base du couple ; un rayon d'indice non positif |
| `bad_request`, `unknown_action`, `queue_full` | comme pour la liaison |

## 5. Le pointage, lecteur des solutions

**[arbitrage de l'architecte, 2026-10-18]** Un solveur d'un seul fil ne publie pas pendant qu'il
résout. **Un abonné juge qu'une solution est périmée par l'âge de la trame résolue, qu'elle porte, et
non par l'arrivée d'un message à cadence fixe.**

- **L'âge** d'une solution est celui de sa trame, `maintenant − (frame.exposure.end_ns −
  frame.exposure.uncertainty_ns)` (§ 2.4), sur `CLOCK_BOOTTIME`. Il ne dépend ni de la cadence du
  solveur, ni d'un message reçu : un solveur figé ou mort laisse vieillir sa dernière solution, et
  l'âge le dit sans rien d'autre. Pour le sync, la liaison le vérifie de nouveau, sur la fenêtre que
  le pointage lui passe, juste avant d'écrire `:CM#` et au retour de cette écriture (la dégradation,
  G3) : le pointage peut écarter avant, il ne juge pas seul.
- **Les seuils sont ceux de la dégradation**, pas de ce contrat : `‹âge max›` (2 s, au retour de
  l'écriture de `:CM#` ou de `:A<k>#`) pour le sync et OPM, `‹âge max tenue›` (3 s, à l'arrivée) pour
  la tenue (la dégradation, § 3.2 ; S91).
- **Une solution trop vieille, ou aucune solution acceptée : le pointage n'agit pas, et le dit**
  (architecture, tableau des processus). Il refuse le sync, le goto de centrage et les gestes d'OPM
  qui en dépendent, avec le motif `no_solve` ; avec `camera_absent` si l'état de la caméra dit
  `present: false`, ou si la caméra se tait ; il publie l'un ou l'autre dans son état. Pendant une
  tenue, c'est S89 et S91 de la dégradation (le ciel perdu, la latence anormale) : **sans mesure
  valide, Cyclops ne corrige pas sur le ciel**, la contre-réaction se coupe ; l'anticipation d'une
  fiche valide continue, la tenue à l'aveugle, et ce qui l'arrête est une perte de validité de la
  fiche, jamais l'âge de la dernière solution (S89).
  *Remplace « Pendant une tenue, c'est S89 et S91 de la dégradation (le ciel perdu, la latence
  anormale). » seul : sans ciel, Cyclops continue sur la fiche [H 2026-10-24 ; la spec de l'atelier,
  § Le niveau d'exigence, corrigée le même jour].*
- **L'encadrement du sync** est jugé par la liaison, pas par le pointage [arbitrage de
  l'architecte, 2026-10-18, E12-2]. Le pointage lui passe la fenêtre de pose de la trame résolue
  (`7_Docs/contrat-socket-liaison.md` § 4.6, `exposure`) ; la liaison compare `[start_ns −
  uncertainty_ns, end_ns + uncertainty_ns]` à son historique de lectures `:GXAS#`, datées à l'envoi
  et à la fin de la réception : la lecture d'avant est la dernière reçue avant le début de
  l'intervalle, celle d'après la première envoyée après sa fin, et elle accepte ou refuse le sync
  avec son motif (la dégradation, § 4.2, P10). Une trame dont l'horloge n'est pas `boottime` ne sert
  pas au sync (§ 2.4).
- **Le silence des sockets** sert à l'affichage, pas à la décision : un solveur se tait au plus
  `time_budget` en résolvant, plus une `‹période état›` ; au-delà de `‹silence solveur›` (§ 8), le
  pointage, le HAT et le panneau le disent muet. La caméra se tait au plus une tranche de service :
  au-delà de `‹silence caméra›`, muette.

## 6. Les deux signes de vie

**[arbitrage de l'architecte, 2026-10-18]** Il y a deux signes de vie, et Q8 de la note
d'architecture fait foi sur le premier.

**1. Le `heartbeat` au superviseur** (Q8). Chaque processus l'envoie **depuis sa boucle principale**,
jamais depuis un fil à part qui vivrait encore boucle figée, par `HeartbeatSender`
(`4_Firmware/messages/src/heartbeat.rs`), sur la socket de datagrammes que le superviseur lui donne.
Un battement manquant : le superviseur tue le processus, le relance, et le journalise.
- **La caméra** bat toutes les secondes, comme la liaison (`contrat-socket-liaison.md` § 7) : sa
  boucle n'attend jamais plus d'une tranche de service.
- **Le solveur** bat avant et après chaque résolution, et entre deux toutes les secondes. **Sa
  période annoncée (`period_ns`) dépasse son délai maximal de résolution**, `time_budget` (5 s par
  défaut, `4_Firmware/solve/README.md:169-185`), qui borne déjà la pire résolution : un solveur d'un
  seul fil la tient donc, quoi que donne une trame chargée. Une résolution dépasse `time_budget` d'au
  plus une extraction de la plus grande image qu'il accepte (même source) : sa période vaut **deux
  fois `time_budget`** par défaut, et doit rester plus grande que `time_budget` plus l'extraction
  d'une trame de sa source (167 ms au pire pour l'IMX296 sur le Pi dans E-0, **sans ciel**, sur une
  trame synthétique : § 11 ; l'extraction sur le ciel est [E-2 M6]) [I : deux fois `time_budget`
  laisse 5 s pour cette extraction, une marge qui ne dépend d'aucun chiffre de carte non mesuré].

**2. La publication aux abonnés** (le « à cadence fixe » du corps de la note ; son I7). La caméra
publie son état toutes les 250 ms, plus une fois par trame : son silence au-delà de `‹silence
caméra›` dit qu'elle est morte ou figée. **Le solveur ne publie pas pendant qu'il résout** : un abonné
ne juge donc pas une solution à l'arrivée de ses messages, mais à l'âge de sa trame (§ 5).

**Ce que cette règle laisse, et que seul un second fil fermerait** → **Q1** (§ 12) :
- une requête au solveur pendant une résolution attend sa fin, jusqu'à `time_budget` ;
- un solveur figé n'est dit « muet » qu'après `‹silence solveur›` (≈ `time_budget`), et tué par le
  superviseur qu'après sa période (2 × `time_budget`) ;
- l'état publié ne peut pas dire « je résous la trame n » pendant qu'il la résout.

Aucun ne fausse une décision du pointage, qui ne se fonde que sur l'âge.

## 7. Les motifs

**La table des motifs est unique** (`cyclops_messages::Reason`, `4_Firmware/messages/src/reason.rs`) :
un motif nouveau s'y ajoute, jamais à côté (`contrat-socket-liaison.md` § 5). Ce contrat emploie ceux
qui y sont — `camera_absent` (« Aucune trame de la caméra : Cyclops n'agit pas sur la monture. »),
`no_solve` (« Pas de résolution valide récente. »), `out_of_range`, `bad_request`, `unknown_action`,
`incompatible_version`, `queue_full` — et **en ajoute deux**, que le ticket qui code mettra dans la
table avec leur texte du HAT et leur phrase du panneau :
*Remplace « , à reporter […] par l'architecte » : E9 § 5.4 n'est plus une table, il renvoie
à la crate [A 2026-10-24 ; `contrat-socket-liaison.md` § 5].*

| Motif | Ce qu'il dit | HAT (proposé) | Panneau (proposé) | Où |
|---|---|---|---|---|
| `camera_passive` | la caméra est passive : elle prend les trames d'un autre et ne commande aucune pose (E10, A2) | `Caméra / passive` | « La caméra est en mode passif : Cyclops ne règle pas ses poses. » | `camera.set`, § 3.5 |
| `no_database` | aucune base de solveur pour ce couple (objectif, capteur), ou sa base est refusée (A4) | `Base / absente` | « Aucune base du solveur pour ce couple objectif–capteur. » | `solver.set_field`, § 4.9 ; l'échec `no_database`, § 4.4 |

Les **échecs d'une résolution** (§ 4.4) ne sont pas des motifs : ce sont des sortes de résultat,
dans `last`. Le pointage, lui, refuse avec `no_solve` (§ 5).

## 8. Les cadences et les paramètres

Tous sont des paramètres des deux programmes (options), pas des lois.

| Paramètre | Qui | Valeur | Ce qu'il règle |
|---|---|---|---|
| `‹période trames›` | caméra | 1 s | la durée de trame minimale demandée à libcamera (§ 3.1) ; la spec : 1 image/s |
| `‹trames gardées›` | caméra | 2 | les fichiers gardés sous le répertoire des trames (§ 2.1) |
| `‹période état›` | les deux | 250 ms | l'état publié sans changement ; la cadence de la liaison |
| tranche de service | caméra | 5 ms | la plus longue attente de sa boucle sans servir sa socket ; celle de la liaison |
| `‹gel›` | les deux | 500 ms ; pour le solveur, hors résolution | `loop_froze` |
| battement | caméra | 1 s | § 6 |
| battement | solveur | 2 × `time_budget` (10 s), battu au moins toutes les secondes hors résolution | § 6 |
| `time_budget` | solveur | 5 s (`Params::time_budget`, `solver.rs:41-43`) | la borne d'une résolution ; → **Q2** |
| `‹silence capteur›` | caméra | 2 × pose + 10 s (`settings::frame_wait_bound`, `settings.rs:573-580`) | `stalled` (§ 9 C02) |
| `‹attente réglage›` | caméra | 2 × pose + 10 s, de même | la réponse de `camera.set` (§ 3.4) |
| `‹pas de trame›` | solveur | `‹âge max tenue›`, 3 s | `source.status: no_frame` : une trame plus vieille ne sert plus à la tenue [D] |
| `‹silence source›` | solveur | 4 × `‹période état›` de la source (1 s) | `source_lost` |
| `‹silence caméra›` | abonnés | 4 × 250 ms (1 s) | la caméra dite muette |
| `‹silence solveur›` | abonnés | `time_budget` + 2 × 250 ms | le solveur dit muet (§ 5) |
| incertitude de la date | caméra | la durée de la pose, tant que [E-2 M5] n'a pas tranché | § 2.4 |

## 9. La dégradation

Au format de la dégradation (`7_Docs/degradation-sync-teenastro.md` § 5) : **Source**, **Détecte**,
**Fait**, **N'émet pas**, **Revient en**, **Laisse**, **Preuve**. Les situations sont numérotées
C01 à C10, pour ne pas se mêler aux S de la dégradation. « Laisse » dit la monture : aucun des deux
processus ne la touche, et le pointage n'agit que sur une solution acceptée et assez jeune. Les
preuves sont des tests hôtes à écrire, contre une fausse caméra (une source qui publie des trames
synthétiques sous la forme du § 2) et un faux solveur (architecture, « Les frontières » : chaque
frontière se teste contre un faux de l'autre côté).

**C01 — La caméra absente.** Au démarrage, aucune caméra ; ou une caméra dont le couple ne nomme pas
le capteur.
- *Source* : la spec (« Sans caméra, Cyclops n'agit pas ») ; le motif `camera_absent`.
- *Détecte* : la caméra : libcamera ne liste aucune caméra (E-0 n'a pas essayé ce démarrage) ; ou le
  capteur détecté n'est pas celui du couple (§ 2.5).
- *Fait* : la caméra démarre quand même, publie `present: false`, `state: searching` (ou `refused`,
  et `camera_refused`), cherche de nouveau toutes les secondes [I], refuse `camera.set`
  (`camera_absent`). Le solveur : `source.status: no_frame`. Le pointage : `camera_absent`.
- *N'émet pas* : aucune trame ; aucun fichier.
- *Revient en* : `running` à la première caméra trouvée (`camera_found`).
- *Laisse* : la monture : rien.
- *Preuve* : [à écrire `cam_c01_sans_camera_demarre_et_le_dit`] ; sur carte, le démarrage sans
  caméra qu'E-0 n'a pas joué.

**C02 — La caméra qui ne livre plus.** Présente, configurée, mais plus aucune requête ne revient
(un câble à moitié débranché, un pipeline bloqué).
- *Source* : `settings::frame_wait_bound` (`settings.rs:573-580`), la borne de la capture livrée.
- *Détecte* : aucune trame depuis `‹silence capteur›`.
- *Fait* : `state: stalled`, événement `stalled` ; arrête et redémarre la caméra (libcamera `stop`,
  `start`) [I] ; si libcamera la retire, `camera_lost` et C01. Le solveur, plus tard : `no_frame`.
- *N'émet pas* : aucune trame ancienne republiée sous un nouveau numéro.
- *Revient en* : `running` à la trame suivante (`resumed`).
- *Laisse* : rien.
- *Preuve* : [à écrire `cam_c02_capteur_muet_dit_stalled`], la fausse caméra qui cesse de rendre ses
  requêtes.

**C03 — Le processus caméra mort ou figé.**
- *Source* : architecture, Q8.
- *Détecte* : le superviseur : plus de battement ; les abonnés : plus d'état depuis `‹silence
  caméra›` ; le solveur : `source_lost`.
- *Fait* : le superviseur tue et relance la caméra. Le solveur garde sa dernière solution, qui
  vieillit ; il se reconnecte, voit une nouvelle `instance` (`source_restarted`), ne compte pas de
  trames sautées à travers elle.
- *N'émet pas* : le solveur ne résout pas un fichier d'une instance précédente : les noms portent
  l'instance, et la caméra relancée vide le répertoire des trames à son démarrage [I].
- *Revient en* : `running`, numéros repartis de 1.
- *Laisse* : rien.
- *Preuve* : [à écrire `sol_c03_camera_relancee_nouvelle_instance`].

**C04 — Le solveur mort ou figé.**
- *Source* : architecture, Q8 ; I7 ; l'arbitrage du § 6.
- *Détecte* : le superviseur : plus de battement pendant sa période (2 × `time_budget`) ; les
  abonnés : l'âge de `last` qui croît (§ 5), puis le silence au-delà de `‹silence solveur›`.
- *Fait* : le superviseur le tue et le relance ; le relancé repart sans solution (`last` absent) et
  recharge sa base. Le pointage, dès que l'âge dépasse son seuil : n'agit pas sur le ciel,
  `no_solve` ; une tenue continue à l'aveugle sur l'anticipation d'une fiche valide (la dégradation,
  S89). La caméra : rien, elle n'attend pas le solveur (§ 3.1).
  *Remplace « n'agit pas, `no_solve` » : l'anticipation n'attend pas le ciel [H 2026-10-24].*
- *N'émet pas* : le pointage ne garde pas la dernière solution d'un solveur muet au-delà de son âge.
- *Revient en* : la première solution acceptée du solveur relancé.
- *Laisse* : rien de plus que la dégradation ne dit (S89).
- *Preuve* : [à écrire `pnt_c04_solveur_fige_solution_perimee_par_l_age`], un faux solveur qui
  cesse de publier ; [à écrire `sol_c04_battement_depasse_time_budget`] : une résolution qui dure
  `time_budget` ne fait jamais manquer un battement.

**C05 — Une trame trop vieille.** La solution arrive, acceptée, mais sa trame est plus vieille que le
seuil du pointage (un solveur lent, une résolution longue, une source en retard).
- *Source* : la dégradation, § 3.2 (`‹âge max›`, `‹âge max tenue›`), S91.
- *Détecte* : le pointage : l'âge (§ 2.4, depuis `end_ns − uncertainty_ns`) au-delà du seuil de
  l'usage (§ 5) ; pour le sync, la liaison aussi (§ 5, « L'âge »).
- *Fait* : écartée pour cet usage, comptée manquante (S91) ; la latence publiée
  (`timing.published_at_ns − start_ns`). Le solveur la publie quand même : c'est au lecteur de juger
  l'âge pour son usage.
- *N'émet pas* : aucune commande fondée sur elle.
- *Revient en* : la solution suivante.
- *Laisse* : rien.
- *Preuve* : [à écrire `pnt_c05_trame_trop_vieille_ecartee`].

**C06 — « Pas de trame ».** Le solveur est connecté à sa source, et rien n'arrive.
- *Source* : le tableau des processus (« le solveur publie “pas de trame” »).
- *Détecte* : le solveur : aucune annonce nouvelle depuis `‹pas de trame›`, ou aucune depuis la
  connexion.
- *Fait* : `source.status: no_frame`, événement `no_frame` (une fois) ; il continue de publier son
  état et de battre. Le pointage : `camera_absent` si la caméra dit `present: false` ou se tait,
  `no_solve` sinon.
- *N'émet pas* : aucun résultat de résolution sans trame.
- *Revient en* : `waiting` à la première trame (`frames_back`).
- *Laisse* : rien.
- *Preuve* : [à écrire `sol_c06_pas_de_trame_publie_no_frame`].

**C07 — Le solveur plus lent que la caméra.**
- *Source* : l'arbitrage 2 (§ 3.1).
- *Détecte* : le solveur : un numéro de trame qui saute.
- *Fait* : il résout la plus récente, compte les autres (`skipped`, `skipped_before`).
- *N'émet pas* : rien qui ralentisse la caméra : aucun retour vers elle.
- *Revient en* : —
- *Laisse* : rien.
- *Preuve* : [à écrire `cam_c07_solveur_lent_la_camera_n_attend_pas`] : un abonné qui ne lit pas ne
  change ni la cadence de la caméra, ni le nombre de ses fichiers ; [à écrire
  `sol_c07_prend_la_plus_recente_et_compte`] : une source qui publie plusieurs annonces pendant une
  résolution, le solveur prend la dernière, compte les autres `skipped` et aucune `gone`.

**C08 — Le fichier d'une trame effacé ou illisible.**
- *Source* : § 2.1, points 5 et 6.
- *Détecte* : le solveur : le fichier annoncé n'existe plus (`gone`), ou se lit plus court que `bytes`
  (`frame_unreadable`).
- *Fait* : `gone` : compté, la trame suivante attendue ; `frame_unreadable` : un résultat d'échec
  publié. La caméra, si elle ne peut pas écrire : `frame_write_failed`, aucune annonce de la trame.
- *N'émet pas* : la caméra n'annonce jamais un fichier qu'elle n'a pas fini d'écrire.
- *Revient en* : la trame suivante.
- *Laisse* : rien.
- *Preuve* : [à écrire `sol_c08_fichier_efface_compte_gone`], [à écrire
  `cam_c08_repertoire_plein_ne_publie_pas`].

**C09 — Pas de base pour le couple.**
- *Source* : A4 (§ 4.3).
- *Détecte* : le couple de la trame absent de la table, ou sa base refusée par son record.
- *Fait* : chaque trame de ce couple est un échec `no_database` ; `database_refused` une fois.
- *N'émet pas* : aucune solution avec la base d'un autre couple.
- *Revient en* : une trame d'un couple qui a sa base.
- *Laisse* : rien.
- *Preuve* : [à écrire `sol_c09_couple_sans_base_jamais_une_autre`].

**C10 — L'horloge d'une trame n'est pas celle du Pi.** Une source passive (une caméra INDI) date en
UTC d'une autre machine.
- *Source* : E10 § 1.2.
- *Détecte* : `exposure.clock` ≠ `boottime`.
- *Fait* : le solveur la résout et recopie sa date ; le pointage ne s'en sert pas pour le sync
  (§ 2.4, § 5).
- *N'émet pas* : aucun sync fondé sur elle.
- *Revient en* : —
- *Laisse* : rien.
- *Preuve* : [à écrire `pnt_c10_horloge_distante_pas_de_sync`], le jour où une telle source s'écrit.

## 10. Ce que le contrat change aux programmes livrés

`4_Firmware/capture/` et `4_Firmware/solve/` ne changent pas avec ce ticket. Ce que ce contrat
demande du processus caméra et du processus solveur, à côté de leur état livré :

| Livré | Ce que le contrat demande | Où |
|---|---|---|
| `cyclops-capture` capture au plus 100 trames dans des fichiers `.cyraw` (`4_Firmware/capture/README.md:48`) | un processus qui capture sans limite, écrit chaque trame en `tmpfs` et la décrit sur sa socket | § 2.1 |
| les noms de libcamera, champs obligatoires de `.cyraw` (`FORMAT.md:34-40`) | une description sans eux en champ obligatoire | § 2.2, § 2.6 |
| une seule date, `sensor_timestamp_ns` | le début, la fin, l'incertitude, l'horloge | § 2.4 |
| `FrameDurationLimits = [pose, pose + marge]` (`settings.rs:556-571`) | `max(pose, ‹période trames›)` | § 3.1 |
| un programme qui s'arrête à la première trame refusée | un processus qui dit `stalled`, `lost`, et revient | § 9 C01, C02 |
| `cyclops-solve` lit des fichiers `.cyraw` ou JPEG, une base donnée par `--db` (`solve/README.md`, « The program ») | suivre une source, prendre la plus récente, choisir la base par le couple | §§ 4.2, 4.3 |
| `Solution` : centre, roulis, champ, miroir (`outcome.rs:15-32`) | la projection entière, dans la grille de la trame (superpixels ramenés) | § 4.5 |
| `Quality.false_match_probability`, champ commun (`outcome.rs:38-39`) | étiquetée `tetra3` | § 4.4 |
| `Failure` sans échec de programme externe ni de base (`outcome.rs:60-92`) | `external_program`, `no_database`, `frame_unreadable` | § 4.4 |
| `Outcome.sensor_timestamp_ns` | la date entière de la trame, recopiée | § 4.4 |
| aucun algorithme ni base nommés dans la sortie | `algorithm`, `database` | § 4.4 |

## 11. Ce qui reste à mesurer, au cours d'E-2

Chaque mesure est nommée, pour qu'un essai la reprenne. Aucune n'a de chiffre dans ce contrat qui ne
vienne d'E-0.

**Les chiffres d'E-0 ont été mesurés sans ciel** : de nuit, en intérieur, caméra posée
(`essais/E-0/2026-10-18-resultats.md` de l'atelier). Ce sont ceux que ce contrat reprend : l'extraction
de 167 ms (sur une trame **synthétique**, § 6), le chargement de la base en 383 ms à froid (§ 4.3), le
pic de 30 Mo (M4, ci-dessous), l'enveloppe d'une résolution d'environ 0,2 s (Q2, § 12). Sur les trames
réelles d'E-0, une scène d'intérieur, le solveur n'a extrait que du bruit, en environ 150 ms, et n'a
rien résolu. Aucun n'est donc un chiffre de ciel : le temps d'extraction et de résolution, la mémoire
avec de vraies étoiles, sont à mesurer, [E-2 M6] et [E-2 M4]. Aucune règle de ce contrat ne repose sur
eux sans marge écrite.

| Nom | Ce qu'elle mesure | Comment | Ce qu'elle décide |
|---|---|---|---|
| **[E-2 M1] copie** | le coût, en temps CPU et en temps écoulé, de l'écriture d'une trame en `tmpfs` (1 984 512 octets) côté caméra, et de sa lecture côté solveur | chronométré dans les deux processus, sur la durée, à 1 image/s | que la copie reste négligeable (l'arbitrage 1) ; sinon, revenir à l'architecte |
| **[E-2 M2] débit** | les trames publiées, résolues, sautées et perdues par minute, sur la durée | les compteurs des deux états (`frames`) | que le solveur tient 1 image/s, ou combien il en saute |
| **[E-2 M3] latence** | de `start_ns` d'une trame à la publication de sa solution (`timing.published_at_ns`), et jusqu'à sa réception par un abonné | les champs publiés ; un abonné de mesure | `‹latence›` de la dégradation (§ 3.2), et la cohérence avec `‹âge max›`, `‹âge max tenue›` (**Q2**) |
| **[E-2 M4] mémoire** | le pic et la tenue de la mémoire de chaque processus, plus le `tmpfs` des trames | `time -v`, `/proc/<pid>/status` sur la durée | la marge sur les 416 Mo (E-0, sans ciel : 30 Mo de pic pour le solveur seul, 8 trames) |
| **[E-2 M5] fin de pose** | si `SensorTimestamp` est le début de la pose ou le début de la lecture, à quelle résolution, et donc `end_ns` et `uncertainty_ns` | une diode pilotée par une GPIO du Pi, éclairs brefs à des instants `CLOCK_BOOTTIME` connus, balayés autour du début et de la fin de poses longues et courtes : les trames où l'éclair apparaît donnent l'intervalle de pose par rapport à l'horodatage | `basis: measured`, l'incertitude réelle (§ 2.4) ; c'est ce dont le sync (#170) dépend |
| **[E-2 M6] ciel** | le temps d'extraction et de résolution, le taux de résolution, le nombre d'étoiles extraites et appariées, sur de vraies trames de ciel ; le champ réel de l'objectif | E-0 refait dehors, puis E-2 sur la durée | la valeur de `time_budget` sur le Pi (**Q2**) ; le champ attendu de `imx296-16mm` |
| **[E-2 M7] séquence** | ce que vaut le compteur du capteur (`sensor_sequence`) : E-0, pose de 100 ms, a vu 800,5 ms entre les trames 1 et 2, sans trou dans le compteur | des captures où la caméra tarde volontairement à remettre ses tampons en file | si un trou du compteur dit bien des trames perdues (`sensor_gaps`) |
| **[E-2 M8] lignes** | si l'IMX296 pose toutes ses lignes ensemble (`rows: global`), et si le pipeline rapporte `SensorRollingShutterSkew` | la diode de M5, éclair très bref : vu sur toute la trame, ou sur une bande | `rows`, `skew_ns` |
| **[E-2 M9] cœurs** | la charge et la chauffe avec la caméra et le solveur sur des cœurs réservés ou non | `taskset`, la température du SoC | l'affectation des cœurs (architecture, « Les cœurs ») |

## 12. Questions à l'architecte

**Q1 — Un second fil pour le solveur ?** L'arbitrage du § 6 laisse trois cas que seul un second fil
fermerait : une requête qui attend jusqu'à `time_budget` ; un solveur figé dit muet après
`‹silence solveur›` et tué après deux `time_budget` ; un état qui ne peut pas dire « je résous ».
Aucun ne fausse une décision du pointage, qui ne se fonde que sur l'âge.
*Recommandation* : pas de second fil. Les trois cas raccourcissent avec `time_budget` (Q2) ; un
second fil qui publierait vivrait encore boucle figée, ce que Q8 refuse pour le signe de vie, et ne
dirait rien de plus utile que l'âge.

**Q2 — `time_budget` face aux âges de la dégradation.** Une résolution qui finit après `‹âge max›`
(2 s) ne sert pas au sync, après `‹âge max tenue›` (3 s) pas à la tenue ; or `time_budget` vaut 5 s, et
l'âge (§ 2.4) compte la pose tant que `basis` vaut `documented` (1 s pour une pose de 1 s), et ne la
comptera plus quand elle sera `measured`. Jusqu'à 5 s de calcul peuvent ainsi donner une solution
que personne ne peut employer, pendant que des trames plus jeunes sont sautées.
*Recommandation* : fixer `time_budget` sur le Pi d'après [E-2 M6], sous `‹âge max›` moins la latence
de publication ([E-2 M3]), et moins la pose tant que l'incertitude documentée la compte. L'enveloppe d'E-0, environ 0,2 s sans ciel, laisse de la place ;
la mesure sur le ciel décide.

**Q3 — Le couple dans le record d'une base.** Le record de `cyclops-stardb` ne nomme pas le couple
d'une base (`4_Firmware/stardb/README.md`, « The record ») : ce contrat le met dans une table du
solveur (§ 4.3), écrite à la main à côté des bases.
*Recommandation* : ajouter le couple et son champ attendu au record, par un ticket de `stardb` ; la
table du solveur se lirait alors dans les records, et une base ne pourrait plus servir sous le nom
d'un autre couple.

**Q4 — L'indice de position.** tetra3 0.14.0 a un mode suivi (§ 4.8) qu'E10 ne connaissait pas. Le
contrat garde l'indice facultatif, sans abaisser l'acceptation.
*Recommandation* : ne pas s'en servir avant qu'[E-2 M6] dise si la recherche aveugle tient le budget
sur le ciel ; s'il le faut, l'employer avec `strict_hint` faux (la recherche aveugle en secours), et
le pointage le donne d'après la dernière solution acceptée.
