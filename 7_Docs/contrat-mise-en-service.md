# Contrat de la mise en service

**Date** : 2026-10-24
**Dernière révision** : 2026-10-24
**Statut** : actif — la lecture de la mise en service est codée dans la liaison (#363, protocole
`2.1` ; ses micropas lus dans `:GXCS#` depuis #370, protocole `2.2`), ses tests contre la fausse
monture ; son opération reste écrite avant son code, à l'étape 4
de l'ordre (§ 0, « Quand »)
**Référencé par** : `7_Docs/README.md`, `7_Docs/contrat-socket-liaison.md` (§§ 0, 3.1, 3.2, 4.8,
4.9, 5, 6), `7_Docs/contrat-conduite.md` (§ 11 ; § 12, E4), `4_Firmware/liaison/README.md`,
`4_Firmware/liaison/src/commissioning.rs`, `4_Firmware/liaison/tests/commissioning.rs`,
`4_Firmware/messages/src/liaison.rs`
**Dérivé de** : la spec de l'atelier (§ La mise en service, points 1 à 3 et l'heure au GNSS ; H6 ;
§ Le temps), la machine à états de l'atelier (`plans/machine-etats.md` § 1, la ligne Mise en
service ; § 7 ; § 9, les décisions de l'architecte du 2026-10-24, E4 et l'abandon), l'architecture
fonctionnelle de l'atelier (`plans/architecture-fonctionnelle.md` § 3.6, § 12), les invariants de
l'atelier (`invariants.md` A4, A6), le contrat du patch 0006 de TeenAstro tel que l'architecte de
TeenAstro l'a rapporté (`ref/teenastro-patches/README.md`, § #75), tenus hors de ce dépôt ; dans ce
dépôt, `7_Docs/contrat-teenastro.md` (« CT »), `7_Docs/contrat-conduite.md` (« la conduite »),
`7_Docs/contrat-socket-liaison.md` (« SOCK »), le firmware que compile la fausse monture
(`4_Firmware/fake-mount/upstream/`) et le code de la liaison (`4_Firmware/liaison/`)

## 0. Lire ce contrat

**Qui il lie.** **La liaison** (`4_Firmware/liaison/`), seule à tenir le fil de la carte (CT § 0) :
elle **lit** la mise en service et publie ce qu'elle en voit (§ 3), et elle **joue** l'opération qui
l'écrit (§ 4), quand la conduite lui donne la part `mount` du droit de commande (la conduite, § 1).
Ses lecteurs n'y sont liés que par ce qu'ils lisent : **la conduite**, qui en tire la précondition de
la Caractérisation (la conduite, § 5, ligne 2), et **l'interface** (le HAT, la webapp), qui la montre.

**Ce qu'il est.** La traduction en lectures, en trames et en publications de la spec (§ La mise en
service) et des décisions de l'architecte du 2026-10-24 (`machine-etats.md` § 9). **Il ne les
rediscute pas** : là où un point ne se traduit pas, ou contredit une ligne d'un autre document, il le
dit au § 9, avec ce qu'il a retenu.

**Ce que n'est pas la mise en service** :
- **le réglage de la carte** (le rapport, les pas, le sens, le jeu, les courants, le chopper, la
  vitesse sidérale : architecture fonctionnelle § 3.6), qui aura son propre contrat ;
- **les constantes mesurées de la monture** : elles se mesurent en Caractérisation et s'écrivent par
  le réglage [A 2026-10-23, divergence 4 de la relecture #336 ; spec, § La mise en service] ;
- **« la première mise en service » du CT § 6.7 et de la dégradation**, qui est la première séance
  d'OPM (le décalage œil–tube) : un homonyme, sans lien avec ce contrat (§ 9, É6).

**Quand** [A 2026-10-24, `machine-etats.md` § 9, E4 ; architecture fonctionnelle § 12] :
- **la lecture** (§ 3) sert dès l'étape 3 de l'ordre, la première session de banc ; elle est codée
  (#363) ;
- **l'opération** (§ 4) se code à l'étape 4, avec les opérations de réglage. D'ici là, sur le banc,
  la carte se configure avec les outils de TeenAstro, et la lecture la voit faite si elle l'est,
  **quel que soit l'outil qui l'a écrite**.

**Marques.**
- **[H]**, **[A]** : une décision de l'humain, de l'architecte, avec sa date et sa source ;
  **[A 2026-10-24, #354]** : une décision de l'architecte écrite dans l'ordre de mission du ticket
  #354, tenu hors de ce dépôt ; « l'ordre de mission » sans autre mention, c'est lui.
- **[C]** : un fait du firmware, cité `fichier:ligne`. Sauf mention, le fichier est sous
  `4_Firmware/fake-mount/upstream/TeenAstroMainUnit/`, la copie de 1.6.12 (`dbf2e36`) que compile la
  fausse monture, patchs compris, ou sous `4_Firmware/fake-mount/upstream/` pour un fichier de
  `libraries/` ; ses numéros de ligne sont ceux de la copie.
- **[I]** : un choix de ce contrat là où les sources laissent le comment ouvert ; son motif est
  donné. Le ticket qui code peut le contester, en le disant.
- **[à confirmer : où]** : un fait du firmware qu'aucune source montée dans ce dépôt ne tient ; il
  n'est pas affirmé, et dit où il se confirme.
- **[test `nom`]** : le test `nom`, écrit, de `4_Firmware/liaison/tests/commissioning.rs` (la lecture, #363), qui tourne
  contre la fausse monture.
- **[à écrire `nom`]** : le test que le ticket qui code devra écrire (§ 7) : ceux de l'heure au GNSS
  avec 0006, de l'opération et de la conduite.
  *Remplace « **[à écrire `nom`]** : le test que le ticket qui code devra écrire (§ 7). Aucun
  n'existe. » : les tests de la lecture sont écrits (#363).*
- **[carte n]** : le point n du CT § 10.

**Deux H6.** Ce contrat dit **« le plancher matériel »** pour **H6 de la spec** (les drivers TMC
pilotés en SPI). Ce n'est pas **H6 du CT** (pas de recalage par codeurs), que SOCK publie dans
`hypotheses` (SOCK § 3.1) et que la conduite lit pour le push-to (la conduite, § 6). Le § 4.2 emploie
les deux, chacune sous son nom.

**Les instants** sont comptés sur `CLOCK_BOOTTIME`, en nanosecondes, champs `…_ns` (SOCK § 0).

## 1. La mise en service, en bref

Une opération de la liaison, jouée **une fois, avant OPM, jamais en vol** [H 2026-10-18, spec], sur
quatre points [spec, § La mise en service ; `machine-etats.md` § 3, la ligne Mise en service ;
`invariants.md` A4] :

| Point (`points.<nom>`) | S'applique | Lu par | Fait quand | Écrit par | Relu par |
|---|---|---|---|---|---|
| **le plancher matériel** (`hardware`) | toujours | `:GVb#`, `:GVB#` | `:GVb#` rend 1, 2, 3 ou 4 : un driver TMC piloté en SPI | rien : une constante de compilation ; tombé, il rend la mise en service **impossible** | — |
| **les micropas à 1/256** (`microsteps`) | toujours | `:GXCS#`, octet 14 de chaque moteur | les deux exposants valent 8 | `:SXMMR,8#`, `:SXMMD,8#` | `:GXCS#` ; `:GXAS#` |
| **le suivi compensé sur les deux axes** (`tracking_compensation`) | hors alt-az : un type de monture autre que 3 et 4 | `:GXAS#`, octet 2 bits 4-5 | il vaut 2 | `:T2#` | `:GXAS#`, octet 2 bits 4-5 |
| **l'heure au GNSS** (`gnss_time`) | sur une carte 240 ou 260 **qui porte le patch 0006** (§ 2.4) | `:GXTP#`, champ E | il vaut 1 | `:SXTP,1#` | `:GXTP#`, champ E |

*Remplace, à la ligne des micropas, « `:GXMMR#`, `:GXMMD#` » (Lu par), « les deux rendent `8#` »
et « `:GXMMR#`, `:GXMMD#` ; `:GXAS#` » (Relu par) : Cyclops lit la configuration des moteurs en une
trame, `:GXCS#`, pour la publier (`7_Docs/contrat-enregistrement.md` § 10, S1), et les micropas en
tirent leurs exposants : une lecture, deux publications qui ne divergent pas (décision 1 de
l'architecte du 2026-10-24, #370 ; § 9, É4).*

**`commissioning.done`** est vrai quand **tous les points qui s'appliquent sont faits**, lus sur la
carte (§ 3.2) — ni la trace d'une opération de Cyclops, ni un marqueur posé par lui (la conduite,
§ 12, E4).

**La raison de la précondition** [A 2026-10-24, `machine-etats.md` § 9, E4] : une monture mesurée
sous une autre résolution donnerait des constantes dans d'autres unités que celles du guidage.

## 2. Les points, un par un

### 2.1 Le plancher matériel

**Ce que veut la spec** (H6) [H 2026-10-18] : des drivers **TMC pilotés en SPI** — 2660, 5160, ou un
équivalent que TeenAstro sait piloter. STEP/DIR seul et les TMC2209 en UART sont refusés.

**La lecture** (CT § 3.1, fait 6 ; CT § 9, constat 31) :
- `:GVb#` rend `AxisDriver`, le driver pour lequel le firmware est compilé, `%d#` : −1 aucun,
  0 STEP/DIR, 1 TMC26X, 2 TMC2130, 3 TMC5160, 4 TMC2660 [C : `Command_G.cpp:260` ;
  `libraries/TeenAstroStepper/TeenAstroStepper.h:8-11`].
- `:GVB#` rend la carte, `%d#` : 220, 230, 240, 250 ou 260 [C : `Command_G.cpp:259`].
- **Fait** : `:GVb#` rend 1, 2, 3 ou 4, les quatre drivers TMC de l'énumération, chacun piloté par
  sa classe des bibliothèques `TMC26XStepper` et `TMCStepper` [C : `TeenAstroStepper.h:2-3,
  8-17`]. Qu'elles les pilotent en SPI, et que TMC26X (la carte TOS100, `Pins.TeenAstro.h:8-11,
  53-56`) et TMC2130 soient « un équivalent que TeenAstro sait piloter » au sens de H6 [à confirmer :
  par l'architecte de TeenAstro, qui a transmis H6, lue par lui en 1.6.7 et à reconfirmer en 1.6.12
  (spec, H6) ; les deux bibliothèques ne sont pas copiées dans ce dépôt].
- **Impossible** : `:GVb#` rend −1 ou 0, ou une valeur hors de l'énumération. Un TMC2209 en UART n'a
  pas de valeur dans l'énumération de 1.6.11 et 1.6.12 : il ne peut pas être annoncé.
- **Le piège B-22** (constat 31) : une carte 240 compilée pour un « TMC2160 » rend `4#`, comme un
  TMC2660, et ses drivers sont pilotés par le code du TMC2660. **Fait**, avec l'avertissement
  `tmc2160_reads_as_2660` quand `:GVB#` rend 240 et `:GVb#` 4 (spec, H6 : « elle est signalée »).

**La limite** (spec, H6) : `:GVb#` dit pour quel driver le firmware a été construit, pas lequel est
monté. La lecture ne voit que ce que le firmware déclare.

**L'écriture** : aucune. `AxisDriver` est une constante de compilation
(`TeenAstroStepper.h:8-11` ; `Command_G.cpp:259-260`) : le changer, c'est flasher un autre firmware,
hors de Cyclops.

**Tombé** [A 2026-10-24, #354] : la mise en service est
**impossible**, pas « à faire » : `points.hardware.status` vaut `impossible`, `done` vaut faux, et
`impossible` vrai (§ 3.1). L'opération finit aussitôt, sans écrire (`hardware_unsupported`, § 4.2) ;
la Caractérisation reste refusée (§ 3.5).

### 2.2 Les micropas à 1/256

**Ce que veut la spec** [H 2026-10-19] : la résolution moteur **forcée à 1/256** sur les deux axes.
Si la configuration dit autre chose, Cyclops l'écrase : 1/256 est la seule résolution potable pour un
guidage précis ; le défaut de 1/16 n'existe que pour les vieilles cartes.

**La lecture** : `:GXCS#` (CT § 3.1) rend, à l'octet 14 du moteur 1 (octets 0 à 15) et du moteur 2
(octets 16 à 31), l'exposant des micropas de l'axe 1 et de l'axe 2, de 1 à 8 : 2ⁿ micropas par pas.
C'est la valeur que rendent les lectures une à une des micropas (CT § 3.1, fait 7), `ax.motor.micro`,
celle qui tourne [C : `gxcsPackAxis`, `Command_GX.cpp:993-1006` ; `Command_GX.cpp:835-842` ;
`EEPROM.cpp:598-603, 646-651`, qui ramènent à 4 une valeur hors de 1 à 8]. Cyclops n'envoie ni
`:GXMMR#` ni `:GXMMD#` : la même réponse donne la configuration qu'il publie
(`7_Docs/contrat-enregistrement.md` § 10, S1), et le point et elle portent les mêmes exposants, à la
même date. **Fait** : les deux valent 8. **Pas fait** : l'un ou l'autre vaut autre chose ; le point
publie les deux valeurs lues. Une réponse fausse — son octet 89 n'est pas le XOR des octets 0 à 88,
ou elle n'a pas 120 caractères base64 suivis de `#` — est une lecture qui échoue (§ 3.1).
*Remplace « `:GXMMR#` et `:GXMMD#` (CT § 3.1) rendent l'exposant […] `%u#`, de 1 à 8 » et « les deux
rendent `8#`. **Pas fait** : l'un ou l'autre rend autre chose » : une seule lecture, `:GXCS#`
(décision 1 de l'architecte du 2026-10-24, #370 ; § 9, É4).*

**L'écriture** : `:SXMMR,8#`, puis `:SXMMD,8#` (9 caractères chacune, sous les 27 de A3 du CT)
[C : `Command_SX.cpp:671-701`]. La réponse est `1` ou `0`, sans `#` (`Command.cpp:150-152`).
- **Relue** : `:GXCS#` montre 8 à l'axe écrit ; puis un `:GXAS#`, qui montre ce que l'écriture a fait
  à l'état (§ 4.5). *Remplace « `:GXMMR#` ou `:GXMMD#` rend `8#` » : la relecture est `:GXCS#`
  (#370).*
- **Ses refus**, tous `0`, comme une trame mal formée [C : `Command_SX.cpp:675-684`] :
  - **pendant un slew** : `isSlewing()`, c'est-à-dire un goto **ou un guidage quel qu'il soit**
    (impulsion, ST4, boutons, vitesse d'axe) [C : `MountQueriesTracking.cpp:35-38`] — vu dans
    `:GXAS#`, octet 0 bit 1 et octet 3 bits 5-7 ;
  - **quand la configuration fige les micropas**, `isMicroFix` : le fichier de configuration de
    monture compilé définit `D_motorA1micro` ou `D_motorA2micro` [C : `EEPROM.cpp:594-605, 642-653`].
    `Config.Mount.Template.h:11, 19` les fige à 4 ; `Config.Mount.ZH-1.h` et `ZM-1.h` à 8, où le
    point est donc fait. **`isMicroFix` ne se lit pas** sur le fil (spec ; synthèse § 1) ;
  - une lettre d'axe, une longueur ou une valeur hors de 1 à 8 : la liaison ne les forme pas.
  - **En mode moteurs libres** : la copie ne le refuse pas, et `updateRatios` prend alors la géométrie
    des codeurs [C : `MountQueriesTracking.cpp:416-437`] ; la spec annonce ce refus avec les moteurs
    libres eux-mêmes (#48 de TeenAstro) [à confirmer : dans le patch des moteurs libres, quand il
    entrera au CT]. L'opération ne l'envoie pas moteurs coupés (§ 4.2, H4).
- **Ce que Cyclops dit d'un refus** [spec ; H 2026-10-19] : il relit `:GXCS#` et `:GXAS#`
  *(remplace « `:GXMMR#` ou `:GXMMD#` », #370)*. La relecture montre 8 : un autre client l'a écrit
  entre-temps, le point est fait, la
  marche continue. Elle montre un goto ou un guidage : `mount_busy`. Elle montre les moteurs coupés :
  `hypothesis_broken` (H4 du CT). **Sinon, le refus vient de `isMicroFix`** : `microsteps_fixed`
  (§ 6). Cyclops le dit, et **n'insiste pas** : la trame n'est pas renvoyée, l'opération finit en
  échec (§ 4.3).

**Ne s'applique pas** : jamais ; les deux axes, sur tout type de monture.

**Pas de micropas dynamique** : le goto en micropas grossier (`:SXMgR/D`, le patch `0002` de
TeenAstro) n'est pas de la mise en service, et n'est ni lu ni écrit [H 2026-10-23 au soir, spec].

### 2.3 Le suivi compensé sur les deux axes

**Ce que veut la spec** : en équatoriale, `:T2#`. Le défaut d'usine hors alt-az est TC_RA, sous
lequel la carte **refuse tout décalage de vitesse en déclinaison** (`:SXRd` répond `0` :
`Command_SX.cpp:303-323` ; CT § 4.10) ; la tenue équatoriale l'exige.

**La lecture** : `:GXAS#`, octet 2 bits 4-5 (CT § 5.3) : 1 l'AD seule (TC_RA), 2 les deux axes
(TC_BOTH) [C : `Command_GX.cpp:127, 130` ; `MountTypes.h:27`]. La liaison le décode déjà et le
publie, `mount.status.tracking_compensation` (`4_Firmware/liaison/src/gxas.rs:138` ;
`4_Firmware/messages/src/liaison.rs:821`). **Fait** : il vaut 2. **Pas fait** : toute autre valeur.
Aucune trame de plus : la lecture périodique de l'état la porte (SOCK § 3.1).
*Remplace « `4_Firmware/messages/src/liaison.rs:575` » : les lignes ont bougé (#363).*

**Ne s'applique pas** : **en alt-az**, type de monture 3 ou 4 (`:GXAS#` octet 1 bits 4-6 ; CT H3) :
la carte y force les deux axes au démarrage [C : `EEPROM.cpp:246-249`] et refuse `:T1#` et `:T2#`
[C : `Command_T.cpp:86-113`]. Tout autre type, l'indéfini (0) compris, est traité comme l'équatoriale :
c'est ce que fait la carte (`isAltAZ`, `MountQueriesTracking.cpp:61`).

**L'écriture** : `:T2#`, qui répond `1`, ou `0` en alt-az [C : `Command_T.cpp:100-113`]. Elle pose
TC_BOTH, recalcule les vitesses d'axe et l'écrit en EEPROM (`EE_TC_Axis` à 2, par `update` : rien
n'est écrit si la valeur y est déjà) [C : `Command_T.cpp:108-110`].
- **Relue** : le `:GXAS#` suivant montre l'octet 2 bits 4-5 à 2.
- **Avant elle** [spec] : la liaison lit δ, le décalage de vitesse en déclinaison (`:GXAS#` octets
  76-83), parce qu'**une dérive en déclinaison posée plus tôt devient active à la bascule** : sous
  TC_RA, la vitesse de l'axe 2 est forcée à 0 quel que soit δ [C : `MountQueriesTracking.cpp:181-182,
  190-191`]. Elle le publie dans l'étape (`dec_rate_before`, `dec_rate_after`, § 4.4) et **ne
  l'efface pas** : `:SXRd` n'est pas une trame de la mise en service [I : elle n'écrit que sa
  configuration ; le décalage de Cyclops, lui, a déjà été annulé au changement de la part
  `rate_offset` (SOCK § 4.8), donc un δ relu est celui d'un autre client]. La réinitialisation de
  l'estimation en déclinaison que demande la spec est à la boucle, qui lit cette étape.
- **Ce qu'elle ne fait pas** : elle n'efface pas le modèle, et n'annule pas le bail du patch 0004
  (CT § 3.4, « N'annulent pas »).
- **Ses refus** : `0` en alt-az seulement. Cyclops ne l'envoie pas en alt-az ; un `0` sur une monture
  lue équatoriale veut dire que le type a changé entre la lecture et la trame : la liaison relit
  `:GXAS#`, et le point ne s'applique plus, ou l'opération finit `readback_differs` (§ 6).

### 2.4 L'heure au GNSS

**Ce que veut la spec** (§ La mise en service ; § Le temps) : **sur une carte 240 ou 260**,
`:SXTP,1#` (« GNSS owns time »), relu par `:GXTP#`, champ E. L'heure de la carte, et donc celle du
Pi, ne dépend plus d'un client qui réglerait l'heure. Elle vient du patch `0006` de TeenAstro (PR #79,
merge `49188f13`, régénéré par #81, `4f3d30cb`).

**Ce que ce dépôt en sait : rien.** Le patch 0006 n'est ni dans la fausse monture
(`4_Firmware/fake-mount/patches/` : 0001, 0004, 0005) ni au CT, et **la carte cible ne le porte pas**
(CT § 3.4 : « Le PPS (patch 0006 de TeenAstro) […] n'est pas sur la carte cible »). Tout ce qui suit
de 0006 est [à confirmer : dans `0006-gnss-pps-time-base.patch`, quand il entrera dans la fausse
monture et au CT], d'après son contrat rapporté par l'architecte de TeenAstro
(`ref/teenastro-patches/README.md` de l'atelier, § #75) :
- il n'existe que sur les cartes 240 et 260, celles dont le brochage définit le PPS ; ailleurs,
  `:GXTP#` et `:SXTP` n'existent pas ;
- `:SXTP,1#` et `:SXTP,0#` répondent `1` ; toute autre valeur `0` ; la valeur va en EEPROM
  (octet 99), 0 par défaut ;
- `:GXTP#`, en lecture seule, sur tous les ports et dans tous les états, répond
  `S,E,UTC,M,ES,PPM,OFF,AGE,IGN,REL#`, 99 caractères au plus ; **E** vaut 1 ou 0 ;
- E à 1, la carte verrouillée ou en holdover, `:SC`, `:SL`, `:SXT0/1/2` et `:gt#` hors de la maison et
  du parc répondent comme avant, mais ne bougent ni l'horloge ni le TSL ; chacun incrémente IGN.

**Une carte sans 0006** [C, sur la copie] : `:GXTP#` ne répond **rien** — `Command_GX_Time` n'a ni
cas `P` ni `default` (`Command_GX.cpp:762-796`), la réponse effacée avant l'aiguillage
(`Command.cpp:91`) n'est envoyée que non vide (`Command.cpp:115`) ; `:SXTP,1#` ne répond rien non plus
(`Command_SX.cpp:540-542`).

**S'applique** [I] : sur une carte dont `:GVB#` rend 240 ou 260 **et qui porte 0006**. Motif : la
spec dit « sur une carte 240 ou 260 » parce que 0006 n'existe que là ; sur une 240 ou 260 sans lui,
il n'y a pas de `:SXTP` à écrire, et ce point n'est pas un plancher matériel. La Caractérisation n'en
dépend pas (§ 1, la raison de la précondition). § 9, É3.

**La lecture**, donc, en deux temps :
1. **Tant que 0006 n'est pas au CT** : la liaison n'envoie ni `:GXTP#` ni `:SXTP` — ils ne sont pas
   dans le jeu fermé. Le point vaut `not_applicable`, `why` `board` (`:GVB#` n'est ni 240 ni 260) ou
   `pps_patch_not_in_contract` (240 ou 260).
2. **Quand 0006 y sera**, sur une 240 ou 260 : à l'ouverture, `:GXTP#`, attendu sous la forme
   « une réponse ou rien », comme `:CM#` (CT § 3) [I : un silence y dit une carte sans 0006, pas un
   échange raté ; il ne compte pas vers `‹N échecs›`]. Rien, au bout de `‹délai(c)›` :
   `not_applicable`, `why` `board_without_pps`. Une réponse : **fait** si E vaut 1, **pas fait** si
   E vaut 0 ; le point publie aussi S (le verrou).

**L'écriture**, quand 0006 sera au CT : `:SXTP,1#` (8 caractères), qui répond `1` ; **relue** par
`:GXTP#`, E à 1. Un `0` ne devrait pas venir de la forme canonique : l'opération finit
`readback_differs`. Un silence : la carte n'a pas 0006, ce que la lecture aurait dû montrer ;
l'opération finit `readback_differs`, et la liaison relit le point.

**Ce qu'elle ne fait pas** : elle ne règle ni l'heure de la carte ni celle du Pi (CT H7 ; la liaison
ne règle jamais l'horloge du système, SOCK § 8). Elle dit seulement à la carte d'ignorer les réglages
d'heure d'un client hors de la maison et du parc.

## 3. La lecture

### 3.1 Ce que la liaison publie

Un champ nouveau de son état (SOCK § 3.1), **`commissioning`** [I : les noms des champs nouveaux,
laissés libres par l'ordre de mission] :

| Champ | Ce qu'il dit |
|---|---|
| `done` | `true`, `false` ou `"unknown"` (§ 3.2) : le nom que la conduite cite déjà (la conduite, § 3.1) |
| `impossible` | vrai si le plancher matériel est tombé (§ 2.1) : la mise en service ne peut pas se faire, quelle que soit l'opération |
| `points` | les quatre points du § 1 : `hardware`, `microsteps`, `tracking_compensation`, `gnss_time`. Chacun : `status` ; `read`, ce qui a été lu (ci-dessous) ; `read_at_ns` ; `why`, pour un point `not_applicable`, `unread` ou `impossible` ; `warning`, s'il y en a un |
| `read_at_ns`, `cause` | la dernière lecture complète des points qui se lisent à part du `:GXAS#` (§ 3.3) et ce qui l'a demandée : `opening`, `operation`, `relay`, `period`, `request` |
| `operation` | l'opération de la mise en service (§ 4.4) : `running`, ou rien ; `last`, la dernière issue, ou rien |

**`status`**, l'un de cinq :
- `done` : lu, et à la valeur visée ;
- `not_done` : lu, et à une autre valeur ;
- `not_applicable` : ne s'applique pas à cette carte ou à cette monture (§§ 2.3, 2.4) ;
- `unread` : pas encore lu depuis l'ouverture de la session, ou sa lecture a échoué ;
- `impossible` : le plancher matériel seul (§ 2.1).

**`read`**, par point :
- `hardware` : `driver` (`:GVb#`) et son nom (`none`, `step_dir`, `tmc26x`, `tmc2130`, `tmc5160`,
  `tmc2660`, ou `code_<n>`), `board` (`:GVB#`) ;
- `microsteps` : `axis1`, `axis2`, les exposants lus (`:GXCS#`, octet 14 de chaque moteur)
  *(remplace « (`:GXMMR#`, `:GXMMD#`) », #370)* ;
- `tracking_compensation` : `value` (octet 2 bits 4-5), `mount_type` (octet 1 bits 4-6), et
  `reading`, le numéro du `:GXAS#` qui les a donnés (SOCK § 3.1) ;
- `gnss_time` : `board`, et, quand `:GXTP#` sera lu, `owns_time` (E) et `lock` (S).

**À la perte de session**, tous les points repassent `unread` et `done` à `"unknown"` [I : la carte
peut avoir redémarré, été flashée ou reconfigurée ; l'ouverture suivante relit tout, § 3.3]
[test `mes_done_inconnu_avant_l_ouverture_et_apres_une_perte_de_session`].

**Ce que le code a retenu** (#363 ; `4_Firmware/messages/src/liaison.rs`, `Commissioning` ;
`4_Firmware/liaison/src/commissioning.rs`) [I : les noms laissés libres ci-dessus] :
- le nom du driver est le champ `driver_name` de `read` ; `operation` n'est pas publié tant que
  l'opération n'est pas codée ;
- **`why`** : `not_read` (pas lu depuis l'ouverture), `read_failed` (sa lecture a échoué), pour
  `unread` ; `not_tmc_spi`, pour le plancher `impossible` ; `alt_az`, pour le suivi compensé `not_applicable` ;
  `board` et `pps_patch_not_in_contract`, pour l'heure au GNSS (§ 2.4). **`warning`** :
  `tmc2160_reads_as_2660` (§ 2.1) ;
- `read_at_ns` et `cause` ne changent qu'à une lecture de `:GVb#`, `:GVB#`, `:GXCS#` dont aucun
  échange n'a échoué ; la relecture de `:GXCS#` seul en est une (`period`, `relay`) ; à la perte de
  session, ils repassent à rien *(remplace « `:GXMMR#`, `:GXMMD#` » et « la relecture des micropas
  seuls », #370)* ;
- **la configuration des moteurs**, l'état `configuration` de SOCK § 3.1 (#370), se tire de la même
  réponse `:GXCS#`, à la même date : l'exposant du point et celui de la configuration sont égaux
  [test `the_microsteps_point_and_the_configuration_are_one_reading`]. Sur une réponse fausse, le
  point passe `unread` (`read_failed`), et la configuration garde sa dernière valeur bien lue et sa
  date (`7_Docs/contrat-enregistrement.md` § 10, S1)
  [test `a_reply_that_is_not_one_keeps_the_configuration_and_leaves_the_point_unread`] ;
- une lecture du plancher ratée à l'ouverture sans perdre la session se refait à la relecture
  périodique suivante, avec les micropas, tant que le plancher est `unread` ; ensuite `:GVb#` et
  `:GVB#` ne se relisent plus qu'à l'ouverture (§ 3.3)
  [test `mes_plancher_rate_a_l_ouverture_relu_a_la_periode`] ;
- le suivi compensé se lit à chaque `:GXAS#` de la session ; la `cause` de son événement est
  `opening` à l'ouverture, `relay` pour la relecture d'une trame relayée, `request` dans une
  opération demandée, `period` pour la lecture périodique de l'état.

### 3.2 `commissioning.done`

Tiré des points, dans cet ordre :
1. **`false`** si un point lu est `not_done` ou `impossible` : ce qui est lu suffit à le dire ;
2. sinon **`"unknown"`** si un point est `unread` — y compris quand ce qu'on ne sait pas encore,
   c'est s'il s'applique (le type de monture avant le premier `:GXAS#`, la carte avant `:GVB#`) ;
3. sinon **`true`** : tous les points sont `done` ou `not_applicable`.

**Quel que soit l'outil qui les a écrits** [A 2026-10-24, E4] : l'opération du § 4, la raquette par
le relais, l'application de TeenAstro sur l'USB, un firmware compilé avec ses valeurs figées. La
liaison ne garde aucune trace qu'une opération a été jouée pour le dire : `done` ne se lit que sur la
carte. L'issue de la dernière opération (`operation.last`) est publiée à côté, et n'entre pas dans
`done`.

### 3.3 Quand elle lit

| Quand | Ce qu'elle lit | Source, motif |
|---|---|---|
| **à l'ouverture de session** (CT D5), et à chaque réouverture, après une perte de session ou un redémarrage de la carte | `:GVb#`, `:GVB#`, `:GXCS#` ; `:GXTP#` sur une 240 ou 260, quand 0006 sera au CT ; le suivi compensé et le type, au `:GXAS#` de l'ouverture | l'ordre de mission ; une carte redémarrée a pu être flashée (`:GVb#`) ou reconfigurée |
| **à chaque `:GXAS#`** | le suivi compensé et le type de monture, dans la lecture elle-même | sans trame de plus (§ 2.3) |
| **dans l'opération et à sa fin** | chaque point qu'elle écrit, relu aussitôt ; puis tous, à sa dernière étape (§ 4.3) | l'ordre de mission : « chaque étape relue » |
| **après une trame relayée qui peut changer un point** : `:SXM…#`, `:T1#`, `:T2#`, `:SXTP…#`, `:$…#` | `:GXCS#`, les micropas et la configuration, et `:GXTP#` quand il sera lu ; le `:GXAS#` suivant porte le suivi compensé | la ligne « la configuration de la carte change » (`machine-etats.md` § 7 ; la conduite, § 5, ligne 15), vue par le relais ; la garde « réglages » du CT § 0 la fait déjà pour la réfraction, le recalage et le site (§ 9, É7) |
| **toutes les `‹relecture mise en service›`** (10 s, `--commissioning-ms`) [I], quand le fil est libre : entre deux travaux, comme la lecture de l'état — jamais au milieu d'une opération ni d'une trame relayée (SOCK § 4.3) [test `mes_carte_configuree_par_un_autre_outil_lue_faite`] [test `mes_cout_sur_le_fil_a_l_ouverture_et_a_chaque_relecture`] | `:GXCS#`, les micropas et la configuration, et `:GXTP#` quand il sera lu | la même ligne, pour un autre client sur l'USB : `:SXMM` n'y laisse aucune trace que `:GXAS#` montre toujours (il n'efface le modèle que s'il y en avait un). Motif de la période : la lecture coûte 22,0 ms (§ 3.4), 0,22 % du fil — un `:GXAS#` en tient 24,8 (CT § 5.1) —, et le banc doit voir la carte configurée par l'outil de TeenAstro sans relancer la liaison |
| **sur demande** : l'action `mount.read_commissioning` (§ 4.7 ; SOCK § 4.9) | tous les points | [I] : l'interface la demande quand l'utilisateur dit avoir configuré la carte ; une lecture, que le droit ne couvre pas |

`:GVb#` et `:GVB#` ne se relisent qu'à l'ouverture : ce sont des constantes de compilation, et un autre
firmware ne vient qu'avec un redémarrage de la carte, donc une réouverture.

*Remplace, ligne de la relecture périodique, « (10 s) [I], quand le fil est libre » : l'option et
la lecture de « libre » que le code a retenues (#363).*
*Remplace, à l'ouverture, « `:GVb#`, `:GVB#`, `:GXMMR#`, `:GXMMD#` » ; après une trame relayée et à
la relecture périodique, « les micropas, et `:GXTP#` » ; et « la lecture coûte 3,1 ms (§ 3.4), 0,03 %
du fil » : `:GXCS#` est la seule trame qui lit la configuration, micropas compris, à leurs occasions
et à aucune autre (décisions 1 et 2 de l'architecte du 2026-10-24, #370)
[test `mes_cout_sur_le_fil_a_l_ouverture_et_a_chaque_relecture`].*

**Un `status` qui change à une lecture**, l'ouverture comprise (de `unread` à ce qui est lu), est
l'événement `commissioning_read` ; la perte de session, qui n'est pas une lecture, ne l'est pas : elle
est `session_lost` [I, #363].

**Un changement hors de Cyclops** — un point dont le `status` change hors de l'opération (§ 4) — est
l'événement **`commissioning_read`** (§ 4.4), avec le point, son état d'avant et d'après, et la
cause de la lecture. C'est par lui que le détenteur de la Caractérisation apprend que la configuration
a changé sous sa mesure (la conduite, § 5, ligne 15, `board_changed`) : la conduite, elle, ne quitte
pas la Caractérisation sur un `done` qui tombe (la précondition se juge à l'entrée, ligne 2).

### 3.4 Ce que coûte la lecture

À 57 600 bauds, un octet occupe 0,174 ms (CT § 3.3). Les longueurs de réponse sont les plus longues
que permettent les domaines du § 2 ; la latence de la carte, un tour de boucle au moins, n'est pas
comprise ([carte 23]).

| Lecture | Octets émis | Octets reçus, au plus | Sur la ligne |
|---|---|---|---|
| `:GVb#`, `:GVB#` | 5 chacune | 4 chacune (CT § 3.3) | 1,6 ms chacune |
| `:GXCS#` | 6 | 121 (120 caractères base64 et `#`, CT § 3.3) | 22,0 ms |
| le suivi compensé | — | — | rien : dans le `:GXAS#` périodique (24,8 ms, CT § 5.1), qui se lit de toute façon |
| `:GXTP#` [à confirmer : 0006] | 6 | 100 (99 caractères et `#`) | 18,4 ms ; sur une carte sans 0006, 1,0 ms et `‹délai(c)›`, 30 ms, sans réponse |

Ce qu'en fait chaque occasion du § 3.3 :
- **à l'ouverture**, hors d'une 240 ou 260 portant 0006 : 145 octets, **25,2 ms** de ligne et trois
  latences, ajoutés à l'ouverture de D5 ; avec `:GXTP#`, 251 octets, **43,6 ms** et quatre
  latences ;
- **la relecture périodique, ou après une trame relayée** : `:GXCS#`, 127 octets, **22,0 ms** et une
  latence ; avec `:GXTP#`, 233 octets, 40,5 ms ; à 10 s, 0,22 % du fil (0,4 % avec `:GXTP#`) ;
- **sur demande** : comme à l'ouverture.

*Remplace, au tableau, « `:GXMMR#`, `:GXMMD#` | 7 chacune | 2 chacune (`8#` : un chiffre de 1 à 8) |
1,6 ms chacune » ; et « 36 octets, **6,3 ms** de ligne et quatre latences […] avec `:GXTP#`, 142
octets, **24,7 ms** et cinq latences », « `:GXMMR#` et `:GXMMD#`, 18 octets, **3,1 ms** et deux
latences ; avec `:GXTP#`, 124 octets, 21,5 ms ; à 10 s, 0,03 % du fil (0,2 % avec `:GXTP#`) » :
la lecture est `:GXCS#`, recomptée sur le CT § 3.3 (6 octets émis, 121 reçus), à 0,1736 ms l'octet
(décision 1 de l'architecte du 2026-10-24, #370). Et la note « Le CT § 3.3 compte la mise en
service, « une fois », comme `:GVb#`, `:GVB#`, `:GXCS#`, 144 octets, 25,0 ms. `:GXCS#` porte toute la
configuration des moteurs, constantes comprises ; depuis que les constantes sont au réglage, les
micropas suffisent, et `:GXMMR#` et `:GXMMD#` coûtent moins (§ 9, É4). » : É4 est retourné. Le CT
§ 3.3 compte cette même lecture 144 octets, 25,0 ms ; ses propres lignes (`:GVb#`, `:GVB#` : 5 émis,
4 reçus ; `:GXCS#` : 6 et 121) en font 145 : ce contrat compte sur ses lignes.*

### 3.5 Comment la conduite la lit

- **Elle est abonnée à l'état de la liaison** (la conduite, § 2.1) et recopie, à chaque état reçu,
  `commissioning.done` dans le sien (la conduite, § 3.1, champ `commissioning`).
- [I] **Elle le tient pour `"unknown"`** tant qu'elle n'a pas reçu un état de l'instance de la liaison
  en cours, et dès que la liaison est absente (sa connexion fermée, ou son état muet plus de
  `‹silence liaison›`, la conduite § 10). Motif : la lecture est celle d'une instance de la liaison
  sur une session ; sans elle, rien ne dit que la carte n'a pas changé.
- **Ligne 2** (la conduite, § 5) : `mode.enter` `characterisation` en Repos passe si la copie vaut
  `true` ; sinon, `false` ou `"unknown"`, il est refusé **`commissioning_needed`** — le nom déjà publié
  (la conduite, §§ 4.4, 9). [I] Son `detail` nomme les points qui ne sont pas `done`, ou
  `hardware_unsupported` quand `impossible` est vrai, ou `unknown` : l'interface dit ainsi « à faire »
  ou « impossible », comme le veut la décision sur le plancher tombé (§ 9, É13).
- **Lignes 8 et 9** : la fin de la Mise en service se lit dans `commissioning.operation.last` (§ 4.4) :
  son `generation` est celle du droit que la conduite a donné ; `outcome` `done` est la ligne 8,
  `failed` la ligne 9 avec son `reason`. Une issue `aborted` suit un retrait du droit que la conduite
  a elle-même décidé : elle n'y lit rien de plus.

## 4. L'opération `mount.commission`

### 4.1 Qui la commence

**La liaison elle-même**, quand la part `mount` du droit de commande passe à **`liaison`** — ce que la
conduite ne donne qu'en Mise en service (la conduite, § 1, décision 4 de #341 ; SOCK § 4.8) :
- **elle commence** à l'acceptation d'un `command.set` qui fait passer `mount` d'une autre valeur à
  `liaison` ; elle porte la `generation` de ce droit. [I] Le champ `mode` n'y est pas lu : la liaison
  applique un droit, pas une intention (SOCK § 4.8) ;
- un `command.set` d'une génération nouvelle qui laisse `mount` à `liaison` ne la recommence pas ;
  une opération finie ne recommence qu'à un nouveau passage de `mount` à `liaison` [I : la conduite
  redonne le droit en vigueur au retour de la liaison, la conduite § 7 ; l'opération n'écrivant que ce
  qui n'est pas fait (§ 4.3), la recommencer ne réécrit rien de fait] ;
- **demandée par un client** sur la socket, elle est refusée **`no_command_right`**, `detail`
  `liaison`, et rien ne part : `liaison` est un rôle sans uid (la conduite, § 2.2), qu'aucun client ne
  détient. Elle est quand même dans la table des opérations, et dans le `actions` du `hello`, jugée
  sur la relecture (SOCK § 4.9) [I : l'interface lit ainsi ce que la liaison sait jouer ; et elle passe
  par la même file que tout le reste, sérialisée sur le fil (CT D2)].

**Jamais sous une autre part** : ni sous `rate_offset`, que personne ne détient en Mise en service,
ni en Service, où `mount` est au pointage (la conduite, § 1). C'est la contrainte des écritures
durables (`invariants.md` A4) : § 5.

### 4.2 Ses préconditions et ses refus

**Avant chaque étape** (§ 4.3), dans cet ordre, sur la dernière lecture de l'état, puis sur le
`:GXAS#` que l'étape lit d'abord :

| Ce qui est jugé | Si ce n'est pas tenu | Source |
|---|---|---|
| **le droit** : `mount` vaut toujours `liaison` | l'opération **s'arrête**, `aborted` (§ 4.6) | la conduite, § 11 |
| **la session** : `identified` (SOCK § 3.1) | l'opération **attend**, suspendue, motif de la session ; elle reprend à son retour par une relecture (§ 4.6) | la conduite, § 5, lignes 10 et 11 ; § 6 |
| **H4, H5 et H6 du CT** : les moteurs actifs (octet 5 bit 3), la réfraction de la carte coupée (`:GXrg#`, `:GXrt#`), pas de recalage par codeurs (octet 5 bits 0 et 2, `:GXEO#`) ; H1 tient avec la session | **attend**, suspendue, `hypothesis_broken` ; elle reprend quand la relecture les montre tenues | CT § 6.1 ; `invariants.md` A5 ; spec, l'ordre qui tient, « hors du mode moteurs libres » |
| **le plancher matériel** (§ 2.1) | **finit en échec**, `hardware_unsupported`, sans rien écrire | [A 2026-10-24, #354] |
| **la monture immobile** : ni goto (octet 0 bit 1), ni guidage (octet 3 bits 5-7), ni spirale (octet 1 bit 7), ni parc en cours (octet 0 bits 4-5 à 1) | **finit en échec**, `mount_busy` (existant) | `isSlewing()`, le refus de `:SXMM` (§ 2.2) ; spec, l'ordre qui tient, « la monture arrêtée » |
| **pas de séance d'alignement ouverte** : la phase d'alignement (octet 100 bits 0-1) au repos, pas de séance `:AA#` de la raquette (`handset.aa_session`) | **finit en échec**, `session_open` ou `handset_session` (existants) | [I : l'écriture des micropas efface le modèle en cours de construction (§ 4.5) ; une séance ouverte est un OPM en cours, « avant OPM » (§ 5)] |

[I] **Pourquoi attendre ici et finir là.** La session et les hypothèses sont des machines de la
liaison : leur motif tombe seul, et la conduite suspend la Mise en service pour lui (la conduite,
§ 6) ; la reprise est la case « le motif tombe » de la table. Un mouvement, une séance ou un matériel
sont des faits de la carte que l'utilisateur doit changer : l'opération le dit, et il la relance.

**Le suivi** peut tourner [I] : `:SXMM` ne le refuse pas, et `updateRatios` remet la consigne de
chaque axe sur sa position (`MountQueriesTracking.cpp:423-424, 434-435`) ; la spec ne dit « monture
arrêtée » que du mouvement (son ordre, point 1).

**Ses refus en marche**, à une étape (§ 4.3) : `microsteps_fixed` (§ 2.2), `readback_differs`
(§ 6), `mount_busy` et `hypothesis_broken` quand c'est la relecture d'un `0` qui les montre (§ 2.2) ;
**`exchange_failed`** quand un échange de l'étape échoue (SOCK § 4.4) : la liaison réconcilie (D4),
et l'opération finit, sans rejouer la trame [I : SOCK, « une opération n'est jamais rejouée » ; ce
qui a pris se lit à la relecture suivante, et l'utilisateur relance].

### 4.3 Les étapes, chacune relue

Une étape tient le fil de sa première trame à sa dernière (CT D2) ; **entre deux étapes**, la file de
la liaison sert ce qui attend (le relais, les lectures, les autres requêtes) [I : chaque étape relit
elle-même ce sur quoi elle se fonde ; la plus longue, celle d'un axe des micropas, tient le fil
environ 75 ms, latences de la carte non comprises, sous les 4 000 ms de la raquette portée].
Chaque étape commence par les préconditions du § 4.2.
*Remplace « la plus longue tient le fil une soixantaine de ms » : ses relectures sont `:GXCS#`, 22,0 ms,
non plus `:GXMMR#` ou `:GXMMD#`, 1,6 ms (#370).*

| Étape (`step`) | Ce qui part | Ce qui la juge |
|---|---|---|
| **1. `read`** | `:GXAS#`, puis la lecture complète du § 3.3, « à l'ouverture » | les points et `done`, publiés (`cause` `operation`). `done` vrai : l'opération finit `done` ici, **sans rien écrire**. Le plancher tombé : `hardware_unsupported` |
| **2. `microsteps_axis1`** — si l'axe 1 n'est pas à 8 | `:GXAS#` ; `:SXMMR,8#` ; `:GXCS#` ; `:GXAS#` | `1` et l'axe 1 à 8 dans `:GXCS#` : fait. Un `0` : la règle du § 2.2. `1` mais l'axe 1 à autre chose que 8 : `readback_differs` |
| **3. `microsteps_axis2`** — si l'axe 2 n'est pas à 8 | `:GXAS#` ; `:SXMMD,8#` ; `:GXCS#` ; `:GXAS#` | de même, l'axe 2 |
| **4. `tracking_compensation`** — si le point s'applique et n'est pas fait | `:GXAS#` (δ avant, § 2.3) ; `:T2#` ; `:GXAS#` | `1` et l'octet 2 bits 4-5 à 2 : fait. La règle du `0` du § 2.3 |
| **5. `gnss_time`** — si le point s'applique et n'est pas fait (quand 0006 sera au CT) | `:GXAS#` ; `:SXTP,1#` ; `:GXTP#` | `1` et E à 1 : fait. Sinon `readback_differs` (§ 2.4) |
| **6. `final_read`** | `:GXAS#`, puis la lecture complète | `done` vrai : `done`. Sinon `failed`, `readback_differs`, `detail` les points qui ne sont pas faits |

*Remplace, aux étapes 2 et 3, « `:GXMMR#` » et « `:GXMMD#` » (Ce qui part), « `1` et `8#` », « `1`
mais autre chose que `8#` » et « de même » : l'opération, écrite avant son code, relit aussi par
`:GXCS#`, la seule source des micropas (décision 1 de l'architecte du 2026-10-24, #370) ; sa relecture
publie la configuration avec le point.*

**Elle n'écrit que les points qui ne sont pas faits** : une étape dont le point est `done` ou
`not_applicable` à l'étape 1 n'est pas jouée, et ne figure pas dans `steps` [l'ordre de mission ;
c'est ce qui fait « une fois » (§ 5) : une deuxième opération sur une carte faite n'écrit rien].
Ainsi un `:SXMM` à 8 sur un axe déjà à 8 — qui effacerait quand même le modèle (§ 4.5) — ne part
jamais.

**L'ordre** [I] :
- **le plancher d'abord** : sans lui, rien ne s'écrit ;
- **les micropas avant le suivi compensé** : l'écriture des micropas remet les vitesses au sidéral, δ
  compris (§ 4.5) ; le δ que lit l'étape 4 est donc celui qui deviendra actif à `:T2#`, et il est nul
  si les micropas viennent d'être écrits ;
- **l'heure au GNSS en dernier** : elle ne dépend d'aucune autre et n'en change aucune.

Sur la ligne, une opération qui écrit tout dure environ 0,32 s, latences de la carte non comprises :
neuf `:GXAS#` au plus (223 ms), les lectures du § 3.4 — deux lectures complètes (50,4 ms) et deux
`:GXCS#` de relecture (44,0 ms) —, et quatre écritures de 1 à 2 ms. *Remplace « environ 0,3 s » : les
relectures `:GXCS#` (#370).* Ce que
l'écriture des micropas coûte à la boucle de la carte (l'EEPROM, `updateRatios`) se mesure sur la carte, avec le
report des écritures au CT (§ 9, É2).

### 4.4 Ce qu'elle publie

**Dans l'état**, `commissioning.operation` (§ 3.1) :
- **`running`** : `generation`, `started_ns`, `step` (son nom, § 4.3), `steps_done` (les étapes
  finies), `suspended_by` (le motif de la session ou `hypothesis_broken`, vide si elle marche) ; rien
  hors d'une opération ;
- **`last`** : `generation`, `outcome` (`done`, `failed`, `aborted`), `reason` (un motif de la table,
  pour `failed` ; `command` ou `conduite_gone` pour `aborted`), `detail`, `steps` (chacune : son nom,
  la trame, la réponse, la valeur lue avant et après, δ avant et après pour l'étape 4, `at_ns`),
  `model_erased` (vrai si l'octet 1 bit 3 est passé de 1 à 0 pendant l'opération), `started_ns`,
  `ended_ns`. Les valeurs d'avant sont **le journal** des anciennes valeurs que veut A4 (§ 9, É11).

**Les événements** (SOCK § 3.2), chacun aussi écrit au journal :

| `kind` | Quand | `body` |
|---|---|---|
| `commissioning_started` | l'opération commence (§ 4.1) | `generation`, les points lus à l'étape 1 |
| `commissioning_step` | une étape qui écrit est finie | l'étape, comme dans `last.steps` |
| `commissioning_suspended`, `commissioning_resumed` | l'opération attend (§ 4.2) ; elle reprend | `generation`, le motif ; à la reprise, la durée |
| `commissioning_ended` | l'opération finit | `last` entier |
| `commissioning_read` | un point change de `status` hors de l'opération (§ 3.3) | le point, `before`, `after`, `cause`, `done` |

### 4.5 L'effet de chaque écriture sur la carte

| Écriture | EEPROM | Le modèle | Les vitesses | Le reste | Source |
|---|---|---|---|---|---|
| `:SXMMR,8#`, `:SXMMD,8#` | l'exposant de l'axe (`eeMicro`) | **effacé, EEPROM comprise** : `updateRatios(true, …)` appelle `initTransformation(true)`, qui invalide T et la tête enregistrés (`EE_Tvalid`, `EE_head_valid`) ; une séance ouverte est perdue | **remises au sidéral** : `updateSideral` → `setTrackingRate(1, 0)`, le mode sidéral, δ à 0 ; le décalage d'un autre client effacé ; le bail du patch 0004 annulé, sans rien restaurer | `pos` remis à l'échelle (× 2^(8 − n)), la consigne posée sur `pos`, la position dans le jeu à 0 (CT § 3.2) ; le driver reçoit le micropas aussitôt ; **la maison et le parc ne sont pas effacés** (`deleteHP` faux) : le parc est enregistré en pas entiers, indépendant des micropas | `Command_SX.cpp:684-698` ; `MountQueriesTracking.cpp:263-269, 414-451` ; `EEPROM.cpp:286-304` ; `Axis.hpp:3` ; `MountParkHomeController.cpp:31-50` ; CT § 3.4, « Les annulations du bail » ; spec [C 1.6.11 : `Command_SX.cpp:651-680`] |
| `:T2#` | `EE_TC_Axis` à 2 | intact | recalculées sous TC_BOTH : **un δ posé plus tôt devient actif** (§ 2.3) ; le bail n'est pas annulé | — | `Command_T.cpp:100-113` ; `MountQueriesTracking.cpp:172-193` ; CT § 3.4 |
| `:SXTP,1#` | l'octet 99 à 1 | intact | intactes | les réglages d'heure d'un client, hors de la maison et du parc, ignorés quand la carte est verrouillée ou en holdover | [à confirmer : 0006] |

**Ce qu'il en suit** :
- **après les micropas, OPM est à refaire** : le modèle est effacé (`model_erased`), et l'angle moteur
  que tient Cyclops change d'unité (CT § 3.2 : `updateRatios` réécrit `pos` sans un pas). C'est
  « avant OPM » (§ 5) ;
- **une valeur réglée change l'empreinte** (architecture fonctionnelle § 3.6) : ce que la boucle
  avait appris tombe ;
- **chaque écriture est durable** (A4, « la configuration de la mise en service ») : elle survit au
  redémarrage de la carte, et la lecture la relit telle quelle.

### 4.6 L'abandon, le retrait du droit, la suspension

[A 2026-10-24, `machine-etats.md` § 9 : « l'abandon d'une mise en service ne réécrit rien en
arrière »]

- **Le retrait du droit** — `mode.abort` de l'utilisateur (la conduite, ligne 6), un push-to que la
  carte montre (ligne 7a), la conduite partie (SOCK § 4.8, `conduite_gone`), un `command.set` qui
  donne `mount` à un autre — **arrête l'opération entre deux étapes** : l'étape en cours va à son
  terme, relecture comprise ; aucune autre ne commence. Issue **`aborted`**, cause `command` ou
  `conduite_gone`.
- **Ce qui est écrit le reste.** Rien ne se réécrit en arrière : chaque étape a écrit la
  configuration visée ; revenir à une configuration qui ne l'est pas ne sert à rien, et l'écriture
  des micropas a de toute façon effacé l'alignement, sans retour. *« La défaire », à la ligne 6 de la
  conduite, ne veut dire que cela : arrêter* (§ 9, É1).
- **La lecture dit ensuite ce qui est fait** : l'étape finie a relu son point ; `done` en tire la
  suite. Une carte laissée à mi-chemin (l'axe 1 à 8, l'axe 2 à 4) se lit `not_done`, et une
  opération suivante n'écrit que l'axe 2.
- **La suspension** (§ 4.2) n'est pas un abandon : l'opération garde sa génération, n'envoie rien, et
  reprend à l'étape 1, qui relit tout — une écriture interrompue par la perte de session a pu prendre
  ou non, et c'est la relecture qui le dit.
- **Une liaison relancée** ne reprend aucune opération (SOCK § 4.8 : elle repart sans droit) ; la
  conduite finit la Mise en service, `holder_gone` (la conduite, § 7 ; ligne 16).

### 4.7 La lecture sur demande : `mount.read_commissioning`

Une lecture, comme celles de #142 (SOCK § 4.1) : sans argument ; les trames de la lecture complète
(§ 3.3) ; résultat, `commissioning` sans `operation` ; jugée sur les réponses. **Le droit ne la
couvre pas** (SOCK § 4.8) : tout client la demande, dans tous les modes. Elle met à jour l'état
publié (`cause` `request`).

## 5. Jamais en vol

La règle **« une fois, avant OPM, jamais en vol »** [H 2026-10-18, spec] se traduit ainsi :

| La règle | Sa traduction | Où |
|---|---|---|
| **jamais en vol** | l'opération ne commence que sous `mount` à `liaison`, que la conduite ne donne qu'en Mise en service ; en Service, `mount` est au pointage, et la conduite refuse la Mise en service depuis Service, Initialisation, Caractérisation et Push-to (`mode_busy`) ; aucune écriture sous `rate_offset`, que personne ne détient en Mise en service | § 4.1 ; la conduite, §§ 1 et 5, ligne 1 ; `machine-etats.md` règle 6 ; `invariants.md` A4, A6 |
| | la monture immobile, à chaque étape : ni goto, ni guidage, ni spirale, ni parc en cours (`mount_busy`) | § 4.2 |
| | les trames de mouvement de l'utilisateur refusées pendant toute la Mise en service (`user_motion` `mode_busy`), l'arrêt excepté | la conduite, § 1, § 5.1 |
| **avant OPM** | pas de séance d'alignement ouverte, de Cyclops ou de la raquette (`session_open`, `handset_session`) | § 4.2 |
| | l'écriture des micropas efface le modèle, et le dit (`model_erased`) : OPM se fait après la mise en service, jamais l'inverse — la mise en service, puis la Caractérisation et le réglage, puis la maison et OPM (spec, « l'ordre qui tient ») | §§ 4.4, 4.5 ; `invariants.md` A4, « à la mise en service […], donc avant la construction du modèle, et suivies d'une reconstruction » |
| **une fois** | l'opération n'écrit que les points qui ne sont pas faits, lus sur la carte : rejouée sur une carte faite, elle n'écrit rien ; et un refus de `isMicroFix` n'est pas insisté | § 4.3 ; § 2.2 |

[I] **Pas de confirmation de l'utilisateur** avant d'effacer le modèle : 1/256 est forcé [H
2026-10-19], et l'utilisateur a lancé la Mise en service lui-même. L'interface lit, avant qu'il la
lance, quels points ne sont pas faits (§ 3.1) : elle peut dire que les micropas effaceront le modèle.

## 6. Les motifs

Ajoutés à la table unique (`cyclops_messages::Reason`, `4_Firmware/messages/src/reason.rs`) par le
ticket qui code, avec leur texte du HAT et leur phrase du panneau, sous la forme du § 9 de la
conduite ; la table est la seule, et l'étude E9 § 5.4 y renvoie (SOCK § 5) :
*Remplace « à reporter […] par l'architecte, comme les autres » : E9 § 5.4 n'est plus une
table [A 2026-10-24].*

| Motif | Texte du HAT (proposé) | Phrase du panneau (proposée) | Où |
|---|---|---|---|
| `hardware_unsupported` | « Matériel / non pris » | « Les drivers des moteurs ne sont pas des TMC pilotés en SPI : Cyclops ne peut pas mettre cette monture en service. » | la liaison : l'opération (§ 4.2) ; le `detail` de `commissioning_needed` (§ 3.5) |
| `microsteps_fixed` | « Micropas / figés » | « Le firmware fige les micropas à une autre valeur que 1/256 : il faut un firmware compilé sans cette valeur figée. » | la liaison : l'opération (§ 2.2) |
| `readback_differs` | « Relecture / différente » | « La carte a accepté l'écriture, mais la relecture montre autre chose : un autre client l'a peut-être changée. Relancez la mise en service. » | la liaison : l'opération (§§ 2.3, 2.4, 4.3) |

Ils servent tels quels : `commissioning_needed` (la conduite, ligne 2), `no_command_right`,
`mount_busy`, `hypothesis_broken`, `session_open`, `handset_session`, `exchange_failed`, et les motifs
de session (`mount_searching`, `mount_mute`, `mount_unexpected_version`).

## 7. Les tests

Ceux de la liaison tournent contre la fausse monture (`4_Firmware/liaison/tests/`), comme ses
suites ; ceux qui demandent une carte que la fausse monture ne joue pas le disent. Ceux de la lecture
sont écrits, dans `4_Firmware/liaison/tests/commissioning.rs` (#363) ; les autres restent à écrire.

**La lecture** (étape 3) :
- chaque point lu fait, ou pas fait :
  [test `mes_plancher_tmc5160_lu_fait`] (la fausse monture rend `3#` et `240#`, CT § 3.1, fait 6) ;
  [test `mes_plancher_step_dir_lu_impossible`] (`:GVb#` réécrit à `0#` sur le fil, comme les tests
  de H1 réécrivent `:GVN#`) ; [test `mes_plancher_2160_de_la_240_signale`] (`4#` sur une 240) ;
  [test `mes_micropas_a_1_16_lus_pas_faits`] (la carte vierge : 4, `EEPROM.cpp:598-603`) ;
  [test `mes_micropas_a_1_256_lus_faits`] ; [test `mes_un_seul_axe_a_1_256_lu_pas_fait`] ;
  [test `mes_suivi_compense_ad_seule_lu_pas_fait`] et
  [test `mes_suivi_compense_deux_axes_lu_fait`] (une monture allemande) ;
  [test `mes_suivi_compense_ne_s_applique_pas_en_alt_az`] ;
  [test `mes_heure_gnss_ne_s_applique_pas_sans_0006_au_contrat`] (ni `:GXTP#` ni `:SXTP` sur le
  fil ; et `board` sur une 250, `:GVB#` réécrit) ; avec 0006 dans la fausse monture :
  [à écrire `mes_heure_gnss_lue_faite`], [à écrire `mes_heure_gnss_lue_pas_faite`],
  [à écrire `mes_gxtp_muet_ne_compte_pas_comme_un_echec`] ;
- **une carte configurée par un autre outil, lue faite** : `:SXMMR,8#`, `:SXMMD,8#`, `:T2#` écrits sur
  le port USB de la fausse monture, sans aucune opération de la liaison ; `done` passe `true` à la
  relecture périodique ou sur demande, et `commissioning_read` le dit
  [test `mes_carte_configuree_par_un_autre_outil_lue_faite`] ; de même par la raquette, relue
  après la trame relayée [test `mes_trame_relayee_relit_les_micropas`] ;
- [test `mes_done_inconnu_avant_l_ouverture_et_apres_une_perte_de_session`] ;
- [test `mes_lecture_ne_change_rien_sur_la_carte`] (l'EEPROM et `:GXAS#` comme sans elle, comme
  le fait 1 du CT § 3.1) ;
- ajoutés par #363 : la lecture sur demande, de tout client, sans `:GXAS#` de plus, `cause`
  `request` [test `mes_lecture_sur_demande_de_tout_client`] ; un client `2.0` qui la demande reçoit
  `unknown_action`, rien ne part (SOCK § 10.7)
  [test `a_client_of_2_0_does_not_know_the_reading_of_the_commissioning`] ; le coût du § 3.4,
  compté en trames à l'ouverture et à chaque relecture
  [test `mes_cout_sur_le_fil_a_l_ouverture_et_a_chaque_relecture`] ; le plancher dont la lecture a
  raté à l'ouverture, relu à la relecture périodique
  [test `mes_plancher_rate_a_l_ouverture_relu_a_la_periode`].

*Remplace « ## 7. Les tests à écrire », « Aucun n'existe. » et, pour chaque test de la lecture
ci-dessus, « [à écrire `…`] » : ils sont écrits (#363).*

**L'opération** (étape 4), derrière un faux de la conduite qui donne `mount` à `liaison` :
- [à écrire `mes_carte_faite_rien_n_est_ecrit`] ; [à écrire `mes_n_ecrit_que_ce_qui_n_est_pas_fait`]
  (l'axe 1 à 8, l'axe 2 à 4 : seul `:SXMMD,8#` part) ;
- [à écrire `mes_operation_complete_relue_puis_done`] (de la carte vierge, sur une allemande : les
  micropas, puis `:T2#`, chacun relu ; le modèle effacé, `model_erased` ; le parc gardé) ;
- **l'abandon entre deux étapes** : le droit retiré pendant l'étape de l'axe 1 ; elle finit, relue ;
  `:SXMMD` ne part pas ; l'axe 1 reste à 8 ; `aborted`
  [à écrire `mes_abandon_entre_deux_etapes_laisse_ce_qui_est_ecrit`] ; de même la conduite partie
  [à écrire `mes_conduite_partie_arrete_l_operation`] ;
- **un refus `isMicroFix`** : sur une variante de la fausse monture compilée avec `D_motorA1micro`
  à 4 (`Config.Mount.Template.h:11`) — une variante qu'elle n'a pas, à ajouter avec ce test ; `0`,
  relu 4, ni goto ni guidage : `microsteps_fixed`, la trame non renvoyée
  [à écrire `mes_refus_ismicrofix_dit_et_pas_insiste`] ; et la même variante à 8 (`ZH-1`) lue faite
  [à écrire `mes_micropas_figes_a_8_lus_faits`] ;
- [à écrire `mes_refusee_en_goto_rien_ne_part`] ; [à écrire `mes_refusee_pendant_un_guidage`] ;
  [à écrire `mes_refusee_seance_ouverte`] ;
- [à écrire `mes_plancher_tombe_finit_sans_ecrire`] ;
- [à écrire `mes_suspendue_hors_session_reprend_par_la_lecture`] ;
- [à écrire `mes_t2_relu_et_delta_publie`] (un δ posé par `:TT#` sous TC_RA, actif après `:T2#`) ;
- [à écrire `mes_demandee_par_un_client_refusee_no_command_right`].

**La conduite** : [à écrire `conduite_recopie_commissioning_done`] ;
[à écrire `conduite_done_inconnu_liaison_absente`] ;
[à écrire `conduite_caracterisation_refusee_detail_du_point`].

## 8. Ce que ce contrat ne décide pas

- **Le réglage de la carte** et ses opérations (architecture fonctionnelle § 3.6) : leur contrat.
- **L'interface** de la Mise en service — ce que le HAT et la webapp montrent de sa marche et de ses
  points : l'étude E9, mise à jour après la relecture (`machine-etats.md` § 8). Les textes du § 6 sont
  des propositions.
- **Ce que fait la tenue** d'un δ devenu actif, et la réinitialisation de son estimation en
  déclinaison (§ 2.3) : à la boucle.
- **Une carte sans PPS** : l'heure de Cyclops sans 0006, et ce qu'en fait chrony, sont au § Le temps
  de la spec et à SOCK § 8.

## 9. Écarts

Ce qui ne se traduit pas tel quel, ou contredit une ligne hors du périmètre de ce ticket ; chacun dit
ses sources et ce que ce contrat a retenu.

- **É1 — « La défait »** (la conduite, § 5, ligne 6, colonne Mise en service : « la liaison arrête sa
  mise en service et la défait (§ 11) ») contre la décision de l'architecte du 2026-10-24 :
  « l'abandon ne réécrit rien en arrière ». **Retenu** : la décision ; « défaire » n'y veut dire
  qu'arrêter entre deux étapes (§ 4.6). **Reste** : la case de la ligne 6, hors du périmètre de #354
  (la conduite, § 11 et E4 seulement), à reporter.
- **É2 — Les écritures et le jeu fermé du CT.** `:SXMMR,8#`, `:SXMMD,8#`, `:T2#` et `:SXTP,1#` ne sont
  pas dans le jeu fermé (CT § 3 ; § 3.1 : « ni `:SXMM` […] Elles viendront avec leurs opérations ») ;
  le CT § 8 exclut `:T…#` et les `:SX…#` de réglage ; `:GXTP#` n'est pas au CT, 0006 n'étant pas dans
  la fausse monture. **Retenu** : la lecture des trois premiers points n'emploie que des lectures du
  jeu fermé (CT § 3.1 : `:GVb#`, `:GVB#`, `:GXCS#`) et `:GXAS#` : elle se code à l'étape 3.
  *Remplace « `:GXMMR#`, `:GXMMD#` » : les micropas se lisent dans `:GXCS#` (#370 ; É4).*
  **Reste** : l'entrée de ces écritures au CT (§§ 3, 8, avec leurs faits et leurs tests contre la
  fausse monture, et ce que coûte à la carte l'écriture des micropas, au § 10), avant que l'opération
  se code, à l'étape 4 ; et 0006, dans la fausse monture puis au CT, avant que l'heure au GNSS se lise.
- **É3 — L'heure au GNSS sur une 240 ou 260 sans 0006.** La spec dit « sur une carte 240 ou 260 » ;
  la carte cible ne porte pas 0006 (CT § 3.4), et sans lui `:SXTP` n'existe pas. **Retenu** [I] : le
  point ne s'applique pas sans 0006 (§ 2.4), et tant que 0006 n'est pas au CT. Conséquence : la
  Caractérisation n'attend pas 0006. **À confirmer par l'architecte** : si le point devait valoir
  `not_done` sur une 240 ou 260 sans 0006, la première session de banc ne pourrait pas entrer en
  Caractérisation sur la carte cible, ni sur la fausse monture (une 240).
- **É4 — Une seule lecture, `:GXCS#`** [décision 1 de l'architecte du 2026-10-24, #370]. La ligne du
  CT § 3.3, « la mise en service, une fois : `:GVb#`, `:GVB#`, `:GXCS#` », est celle que Cyclops
  envoie : `:GXCS#` rend en une trame les neuf valeurs de chaque moteur, que la configuration publiée
  lit pour la fiche (`7_Docs/contrat-enregistrement.md` § 10, S1), et les micropas en tirent leurs
  exposants ; `:GXMMR#` et `:GXMMD#` ne sont pas envoyés. Une seule lecture : le point et la
  configuration ne peuvent pas diverger. La relecture coûte 22,0 ms, 0,22 % du fil à 10 s, contre
  3,1 ms et 0,03 % (§ 3.4) ; un `:GXAS#` tient le fil 24,8 ms (CT § 5.1). Le CT est inchangé, sauf
  son § 3.1 (« Pas encore la liaison »).
  *Remplace « **É4 — Le coût du CT § 3.3.** Sa ligne « la mise en service, une fois : `:GVb#`,
  `:GVB#`, `:GXCS#`, 144 octets, 25,0 ms » date d'une mise en service qui comptait les constantes.
  **Retenu** : `:GXMMR#` et `:GXMMD#` (§ 3.4) ; `:GXCS#` reste la lecture de la configuration entière,
  pour le réglage et l'empreinte de la fiche. Ce n'est pas une erreur de fait du CT : sa ligne reste
  vraie de ce qu'elle lit. Le CT n'est pas changé. » : `:GXCS#` ne servait qu'aux micropas ; il est
  maintenant lu de toute façon pour S1, et É4 se retourne (#370).*
- **É5 — `:GXRd#`.** La spec fait relire `:GXRd#` avant `:T2#` ; le CT ne retient pas `:GXRd#`, qui
  rend la même valeur que `:GXAS#` octets 76-83 (CT § 3, « Ce qui n'est pas retenu »). **Retenu** :
  `:GXAS#` octets 76-83 (§ 2.3).
- **É6 — Les homonymes.** H6 de la spec (le matériel) n'est pas H6 du CT (les codeurs) (§ 0) ; « la
  première mise en service » du CT § 6.7 et de la dégradation est une séance d'OPM. **Retenu** : « le
  plancher matériel » pour l'une, `hypotheses.H6` pour l'autre ; ce contrat ne renomme rien ailleurs.
- **É7 — La garde « réglages » du relais** (CT § 0) relit, après une trame relayée de réglage, « la
  configuration » : `:GXrg#`, `:GXrt#`, `:GXEO#`. **Retenu** : la liaison y ajoute la relecture des
  micropas (et de `:GXTP#`) après `:SXM…#`, `:T1#`, `:T2#`, `:SXTP…#`, `:$…#` (§ 3.3). **Reste** : la
  ligne du CT § 0, à reporter avec É2.
- **É8 — Le refus en mode moteurs libres** (#48 de TeenAstro) : annoncé par la spec [à confirmer] ;
  la copie ne l'a pas (§ 2.2). **Retenu** : l'opération attend H4, les moteurs actifs (§ 4.2), sans
  dépendre de ce refus.
- **É9 — L'en-tête de la conduite** : son « Référencé par » ne nomme pas ce contrat ; ce ticket n'y
  touche que le § 11 et E4. **Reste** : à ajouter.
- **É10 — Les lignes du CT § 3.1 pour `:GXMM`** (`Command_GX.cpp:788-795`) ne sont plus celles de la
  copie de la fausse monture, qui les a en 835-842, les patchs 0004 et 0005 ayant allongé le fichier.
  Le fait reste ; seul le numéro a bougé. Le CT n'est pas changé ; ce contrat cite la copie.
- **É11 — « Restaurable »** (`invariants.md` A4 : « chaque écriture est relue, et son ancienne valeur
  journalisée et restaurable ») contre la décision « l'abandon ne réécrit rien en arrière ».
  **Retenu** : l'ancienne valeur est journalisée (`steps`, la valeur d'avant, § 4.4), et rien ne la
  restaure ; restaurer les micropas ne rendrait pas le modèle effacé. Et « une valeur ne s'écrit que
  si la mesure la distingue de la valeur courante » se lit ici sans mesure : un point ne s'écrit que
  s'il n'est pas fait (§ 4.3). **Reste** : A4, à l'architecte de l'atelier.
- **É12 — Une précondition de mouvement, pas de suivi.** La spec ordonne « la monture arrêtée, hors du
  mode moteurs libres ». **Retenu** [I] : sans goto, guidage, spirale ni parc en cours (`mount_busy`),
  le suivi permis (§ 4.2) ; un suivi arrêté n'est pas exigé.
- **É13 — Le refus de la Caractérisation sur un plancher tombé.** La décision veut que Cyclops dise
  « impossible », pas « à faire » ; la ligne 2 de la conduite ne connaît que `commissioning_needed`.
  **Retenu** : le motif reste `commissioning_needed`, son `detail` porte `hardware_unsupported`
  (§ 3.5) ; un motif propre changerait la ligne 2, hors du périmètre.
