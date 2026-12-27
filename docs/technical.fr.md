# PlanetStudio : documentation technique

*[English version](technical.md)* · [Retour au README](../README.fr.md) · [Guide détaillé](guide.fr.md)

- [Outils en ligne de commande](#outils-en-ligne-de-commande)
- [Architecture](#architecture)
- [Formats décodés](#formats-décodés)
- [Publier une version](#publier-une-version)

## Outils en ligne de commande

`flcli` sert à explorer et extraire les assets :

```bash
cargo run --release -p flcli -- list .. prowler
cargo run --release -p flcli -- extract .. Armor_TR_Male ./extrait
cargo run --release -p flcli -- info .. Armor_TR_Male_HeavyAssault_Base.adr
cargo run --release -p flcli -- obj .. Armor_TR_Male_HeavyAssault_Base.adr soldat.obj
```

Le studio a aussi un mode de rendu sans fenêtre, utile pour les tests et les vignettes :

```bash
planet-studio --capture <dossier_jeu> sortie.png Armor_TR_Male_HeavyAssault_Base.adr Head_Male_Caucasian.adr --pose R_ELBOW=0,0,70 --yaw 30
```

Un modèle suivi de `@OS` est lié à cet os du premier modèle au lieu d'être fusionné (armes d'un MAX :
`Armor_TR_Male_Max_Look001.adr Weapon_TR_MaxAntiInfantryLeft001.adr@L_WEAPON`).
Pour un gros plan, `--zoom 4 --aim 0.35` rapproche la caméra et monte la visée de 35 cm.
`--light 1,-0.3,-0.35` change la direction de la lumière (utile pour juger le relief en lumière rasante).
`--no-shadows` coupe les ombres et `--ground-shadow 0.4` règle l'opacité de l'ombre au sol.
`--actors-lit` empêche le décor d'ombrer les personnages (ils gardent le soleil sous les arbres).
Qualité : `--quality apercu|equilibre|final`, `--msaa 1|2|4|8`, `--fxaa`, `--no-specular-aa`,
`--flora-quality basse|haute`, `--water-quality basse|haute`, `--terrain-quality basse|moyenne|haute|ultra`,
`--shadow-quality off|low|medium|high|ultra`, `--brightness 1.2`, `--supersample 2`, `--bloom 1.5`,
`--ao 0.8`, `--ao-size 0.1`, `--no-bloom` et `--no-ao` (capture : « Équilibré » sans
suréchantillonnage par défaut), `--texture-sharpness 0.5` et `--no-bicubic`.
Post-traitement : `--look neutre|cinema|jeu`, `--exposure 0.5`, `--tonemap aucun|doux|aces|agx`,
`--contrast 1.1`, `--saturation 1.2`, `--temperature 0.3`, `--tint 0.5`, `--game-grading` (ou
`--no-game-grading`, étalonnage du jeu selon l'heure), `--vignette 0.3`, `--grain 0.2`,
`--lens-dirt 0.5`, `--sun-flare 0.6` (et `--flare-zoom 1.5`), `--sharpen 0.5`, `--dof auto` (ou une distance en mètres) et `--dof-blur 1.5`.
`--sun-preset coucher` (ou `studio`, `midi`, `matin`, `nuit`) choisit un soleil prédéfini ;
`--sun 70,20` (azimut, hauteur), `--sun-color 1,0.8,0.6` et `--sun-int 1.2` le règlent finement.
`--light` reste prioritaire pour donner une direction brute. `--sun-key 0:midi --sun-key 90:coucher`
anime le soleil (préréglage, ou `IMAGE:azimut,hauteur[,r,v,b[,intensité]]`) ; avec `--video`,
chaque image a son soleil, et une image fixe prend celui de `--time` ou `--bake-frame`.
`--amb-key 0:1 --amb-key 150:0.25` anime l'intensité d'ambiance (`IMAGE:intensité[,rotation[,r,v,b]]`,
les trois derniers nombres donnant le fond) ; `--background 0.02,0.02,0.05` fixe le fond.
`--ambiance esamir` (ou `studio`, `indar`, `indar-savane`, `amerish`, `nexus`, `dome`, `exterieur`) choisit l'ambiance, avec
`--ambiance-rot 90` et `--ambiance-int 1.5`. La variable `AMBIANCE_PNG=pano.png` enregistre le
panorama construit. `--camo defaut` (ou `aucun`, ou un nom de texture comme `Woodland_TC`) habille
tous les personnages, avec `--camo-scale 6` et `--camo-int 0.8`. `--decal defaut` (ou `aucune`,
ou un nom comme `Decal_AGONcyan_128`) pose une décalcomanie, avec `--decal-opacity 0.8`.
`--tread 0.5` fait défiler les chenilles des véhicules comme s'ils avaient avancé de 0,5 m.
`--decor Indar:139,-2376,250` charge le décor d'une carte autour du point (x, z) du jeu, dans un
rayon de 250 m. `--no-flora` retire la végétation, `--no-terrain` le terrain, `--decor-ground 218.9`
impose la hauteur du sol
et `--decor-shadow 300` la zone ombrée. `--sky-hour 21` choisit le ciel de la carte (heure de 0 à
24) et `--no-sky` le retire. Sans option `--sun*`, le soleil et l'ambiance suivent aussi cette
heure. `--no-fog` retire le brouillard et `--fog-density 2` le double ; `--no-sky-light` garde
l'ambiance de `--ambiance` au lieu de celle du ciel ; `--indar-perso` (après `--look`) applique
l'ambiance d'Indar de PlanetSideLocal. La variable `CIEL_PNG=pano.png` enregistre l'ambiance tirée
du ciel. `--sky-file sky_Indar.xml` impose un fichier de ciel à la carte, par exemple extrait
d'une autre version du jeu : ses fichiers inclus sont lus à côté de lui s'ils y sont, ses
textures viennent toujours du jeu. `--decor-lights 0` éteint
les lampes du décor (`--decor-lights 2` les double). `--no-effects` retire les effets animés du
décor (`EFFETS=1` en donne la liste). `--no-sun-rays` retire les
rayons du soleil et `--sun-rays 2` les renforce.
`--particles neige` (ou `auto`, `aucune`, `feuilles`, `sable`, `papillons`) choisit les particules d'ambiance
(« auto » par défaut, selon le continent du décor), avec `--particles-density 2`, `--particles-size 1.5`,
`--wind 2` (force du vent) et `--wind-dir 90` (direction, en degrés ; 0 = +X). Elles sont prises à
l'instant de `--bake-frame` (ou `--time`), à 30 images/s. `--impact Scorch_Explosion_lg:12,-30` pose
un impact sur le décor, à la verticale du point (x, z) du studio ; `--impact NOM:x,y,z,dx,dy,dz` le
pose là où le rayon partant de (x, y, z) dans la direction (dx, dy, dz) touche une surface (option
répétable). `--fire 0,1.4,30,5` fait tirer 5 coups à la première arme de la scène vers le point (x, y, z) du
studio, à partir de l'image 0 ; une cinquième valeur donne la matière touchée (`METAL`…). L'instant montré
est celui de `--bake-frame` ou `--time`, et `--video` rend toute la rafale. `--steps auto` ajoute à
`--video` les bruits de pas (ou `--steps SNOW` pour imposer un sol). Sans asset, seul le décor est rendu. `--eye x,y,z`,
`--target x,y,z`, `--fov 40` et `--size 1280x720` imposent la caméra et la taille de l'image.

```bash
planet-studio --capture <dossier_jeu> crown.png --decor Indar:1098,64,300 --eye 150,90,150 --target 0,0,0
flcli carte <dossier_jeu> Indar indar.png     # vue d'ensemble, objets en points
flcli zone <dossier_jeu> Indar Biolab         # acteurs placés et nombre d'instances
flcli terrain <dossier_jeu> Indar 0 0         # chunks .cnk1 autour de (0, 0), contrôle du repère
flcli normales <dossier_jeu> Amerish 0 0      # convention des normales rangées dans les textures
flcli melange <dossier_jeu> Indar 0 0         # cartes de mélange des écosystèmes (PNG), vérifiées par la flore
flcli eco <dossier_jeu> Indar 15              # où pousse l’herbe verte (écosystème 15)
flcli teinte <dossier_jeu> Amerish -16 12     # normales des sommets d'un chunk, couleur moyenne de ses quarts
flcli zone <dossier_jeu> Indar @2342,-2079,8  # acteurs ayant une instance à moins de 8 m du point
flcli png <dossier_jeu> snow_strip.dds neige.png  # décode une texture en PNG
flcli sons <dossier_jeu> WPN_Carbine_TR sons\     # décode des sons du jeu (.fsb) en WAV
flcli versions <dossier_jeu> sky_amerish.xml copies   # chaque copie d'un asset dans les archives
flcli audit <dossier_jeu> Hossin              # acteurs, textures, effets et matériaux du décor
flcli materiau <dossier_jeu> GroundFog        # modèles ayant un matériau de cette définition
flcli cherche <dossier_jeu> vol_fog adr xml   # assets dont le contenu contient le texte
```

Animation FBX Mixamo transférée sur un soldat (ici l'image 110, à 30 i/s) :

```bash
planet-studio --capture <dossier_jeu> sortie.png Armor_TR_Male_HeavyAssault_Base.adr Head_Male_Caucasian.adr --anim Dancing.fbx --bake-frame 110
```

Contenu d'un FBX (hiérarchie, positions de repos et en milieu d'animation) :

```bash
cargo run --release -p flcli -- fbx Dancing.fbx
```

## Architecture

```
crates/forgelight   bibliothèque de lecture des formats du jeu
  pack.rs           archives .pack2 (index CRC64, zlib)
  namelist.rs       reconstruction des noms de fichiers (cités, lus dans les sons et effets, construits, devinés)
  dme.rs            modèles DMOD v4 et matériaux DMAT (taille d'index : le bit de poids fort est un drapeau)
  materials.rs      materials_3.xml (dispositions des sommets)
  model.rs          décodage des sommets, poids et os
  fsb.rs            sons du jeu (.fsb) : FMOD FSB5, IMA ADPCM
  skeleton.rs       noms des os, hiérarchie, poses
  adr.rs            acteurs (.adr)
  morpheme.rs       réseaux Morpheme (.mrn) : squelette, tables, clips NSA
  fbx.rs            animations de squelette FBX binaires (exports Mixamo)
  dds.rs            textures BC1 à BC7 (couleur en sRGB, cartes _N et _S en linéaire)
  tga.rs            images TGA (dômes d'ambiance)
  zone.rs           cartes (.zone) : écosystèmes, objets et lumières placés, vue d'ensemble par tuiles
  terrain.rs        terrain (.cnk1 à .cnk5) : quarts, maillage monde, hauteur en un point
  lzham.rs          décompression LZHAM alpha (enveloppe zlib), en Rust pur
  decals.rs         table des impacts du jeu (EffectDefinition, actif sans nom lu par son hachage)
crates/flcli        outil en ligne de commande
crates/studio       l'éditeur (eframe/egui + wgpu)
  render.rs         rendu skinné hors écran, MSAA 1 à 8×
  environment.rs    ambiances : panoramas du jeu, harmoniques sphériques, reflets
  camo.rs           camouflages : catalogue des motifs, réglages par acteur
  decal.rs          décalcomanies : catalogue, réglages par acteur
  impacts.rs        impacts posés sur le décor (ProjDecal) : catalogue, tirage, données du shader
  gunfire.rs        tirs : armes, effets et cadences du jeu, trajectoires, recul
  sound.rs          sons : événements du jeu, distance et direction, mélange
  footsteps.rs      bruits de pas : contacts des pieds, allure, matière du sol
  player.rs         lecture du son dans la vue, calée sur la timeline
  aac.rs            piste son des MP4 : encodeur AAC de Windows (Media Foundation)
  skins.rs          skins des soldats : armures et casques du jeu par faction, sexe et classe
  decor.rs          décor des cartes : sélection dans un rayon, chargement parallèle
  relief.rs         relief du décor : sol sous un point, marches, murs et pentes
  walk.rs           marche automatique entre deux positions, avec les cycles du jeu
  travel.rs         tracé des déplacements au sol dans la vue de travail
  foot_ik.rs        pieds posés sur le sol (IK des jambes à deux os, à l'affichage)
  sky.rs            ciel des cartes : dôme, astres et nuages du jeu selon l'heure (sky_<carte>.xml)
  particles.rs      particules d'ambiance : effets par continent, réglages, textures
  forcefield.wgsl   boucliers et portes IFF : shaders du jeu
  fx/               effets animés du décor : décodeurs `.fxd` et `.xml`, tables du jeu, rendu, lumières
  wake.rs           sillage des personnages dans l'eau du décor (relu dans la timeline)
  app/decor_ui.rs   fenêtre de choix de la carte et du lieu
  scene.rs          acteurs, liens, historique, format projet
  anim.rs           pistes et interpolation
  clips.rs          application et mélange des clips du jeu
  retarget.rs       transfert d'une animation Mixamo sur le squelette des soldats
  dance.rs          danses générées par cinématique inverse (IK à deux os)
  video.rs          export MP4 : encodage H.264 (OpenH264) et AV1 (rav1e), débit, multiplexage ISO BMFF
  export.rs         fil d'écriture des exports : MP4 1 ou 2 passes, GIF animé, images et séquences
  app/gunfire_ui.rs tirs : visée, menu, inspecteur, clés de la timeline
  app/export_ui.rs  fenêtre Exporter : onglets Vidéo / Image, aperçu, transport, repères d'entrée et de sortie
  quality.rs        qualité graphique : réglages, préréglages, application au rendu
  post.rs           post-traitement : occlusion ambiante, bloom, assemblage final
  app.rs            interface, gizmos, timeline
```

## Formats décodés

- **pack2** : en-tête `PAK\x01`, puis une table de 32 octets par asset. Les noms sont identifiés par
  un CRC-64 Jones (réfléchi, init et xorout à `!0`) appliqué au nom en MAJUSCULES. Les données
  compressées commencent par `A1B2C3D4`, suivi de la taille (big-endian) et d'un flux zlib.
- **Hachage Jenkins one-at-a-time en arithmétique signée** : il identifie les définitions de matériau
  (nom tel quel), ainsi que les textures et les os (nom en MAJUSCULES).
- **DME** : la disposition des sommets vient de `materials_3.xml`. Les indices d'os sont locaux à
  chaque draw call et sont traduits via la bone map. Les matrices de liaison inverses sont au format
  4x3 de D3D.
- **Squelette** : les `.dme` ne contiennent ni noms ni parents. Les noms sont retrouvés par un
  dictionnaire de noms hachés, et la hiérarchie par des règles sur le rig humain de PS2, avec un repli
  spatial pour les os inconnus.

- **Morpheme (.mrn)** : le fichier est un bundle d'entrées typées (1 = squelette avec noms, parents et
  pose de liaison ; 2 = table squelette → canaux sous forme de bitset ; 13 = noms des clips ;
  15 = clips). Les clips NSA contiennent deux sortes de canaux :
  - des canaux constants, quantifiés sur 3×16 bits ;
  - des canaux échantillonnés, stockés image par image : positions sur 11:11:10 bits, rotations sur
    3×16 bits sous forme de vecteurs « tangente du quart d'angle ».

  Les clips « Additive » contiennent des écarts purs. Ils se composent en base × écart dans le repère
  local de chaque os, ordre vérifié visuellement. Chaque canal a une moyenne (u8) et des jeux de
  quantification partagés. Un bloc
  « trajectoire » séparé donne le déplacement de la racine depuis le début du clip
  (positions sur 11:11:10 bits, rotations sur 3×16 bits). La pose de liaison du
  squelette Morpheme correspond à celle des `.dme` à 0,06° près.

- **FSB5 (sons)** : un son par fichier. Les armes d'infanterie, les pas et les explosions sont en IMA
  ADPCM (blocs de 36 octets par canal pour 64 échantillons), comparé à ffmpeg sur 150 fichiers ; les
  sons en Vorbis (moteurs) ne sont pas lus. Ce qu'un tir joue vient d'une table sans nom
  (`0018C90AB0F51B6B`, `<Definitions>` avec `SubDef_Default`) : 3 446 événements avec leurs fichiers,
  volume, hauteur, retard, fondu selon la distance et cadence. `rolloffScale` est compris comme la
  distance en deçà de laquelle le son garde son plein volume : une interprétation.
- **Pas** : la table des impacts a aussi des lignes `SFX_Footsteps` (course), `_Walk` et `_Land`, avec
  un événement par matière. Les marques de pas des animations (`Footsteps`, `LeftFoot`) ne servent
  pas : un même mouvement est marqué à des instants différents selon l'arme. Un pas est compté quand la
  cheville, montée de plus de 6 cm, revient à sa hauteur de repos : sur 133 cycles de marche et de
  course du jeu, gauche et droite alternent toujours.
- **FBX (Mixamo)** : FBX binaire 7.x (champs d'en-tête sur 64 bits à partir de 7500, tableaux
  zlib). On évalue chaque nœud `Model` comme le SDK FBX : T · Roff · Rp · Rpre · R · Rpost⁻¹ · Rp⁻¹
  · Soff · Sp · S · Sp⁻¹, avec les angles d'Euler dans l'ordre `RotationOrder`. Les pré-rotations ne
  comptent que si `RotationActive` vaut 1. Les courbes sont interpolées linéairement et
  rééchantillonnées à leur cadence, déduite des clés (en général 30 ou 60 i/s). La pose de repos
  vient des propriétés des nœuds (la T-pose chez Mixamo), ou de la `BindPose` si le fichier en a une.
- **Transfert Mixamo → soldat** : Mixamo est en T-pose et le soldat en A-pose, avec des axes locaux
  différents. Chaque os du soldat est d'abord tourné pour pointer comme son équivalent Mixamo au
  repos. Pour les mains et les doigts, la largeur de la main (index → auriculaire) fixe aussi la
  rotation sur l'axe de l'os. On applique ensuite, image par image, la rotation monde de l'os Mixamo
  par rapport à son repos, puis on repasse en rotations locales. Le repère du FBX est aligné sur
  celui du soldat d'après les hanches et le cou. Les longueurs d'os restent celles du soldat. Hips
  pilote le COG ; PELVIS, les os de torsion (`SHOULDERROLL`, `FOREARM`) et les armes suivent leur
  parent.
- **Squelette Motifect** : il se reconnaît à `LeftShin`, car `LeftLeg` y est la cuisse (le tibia chez
  Mixamo). Ses doigts ont un métacarpien : la première phalange est `Index2`, pas `Index1`. Son
  repos a le bassin à l'origine, les pieds sous le sol : on le remonte pour que l'os le plus bas
  touche le sol, sinon le soldat flotterait à un mètre de haut.
- **Textures de matériau** : le rôle des canaux a été déduit des images (le shader du jeu,
  `Character.efb`, n'est pas dans les archives lues) :
  - `_N` est au format DXT5nm : X dans A, Y dans G (R copie G, B est un masque). La convention est
    celle d'OpenGL (Y vers le haut de l'image), vérifiée par le rotationnel de la carte. Les
    sommets des personnages n'ont pas de normale mais une tangente (+u) et une binormale (−v) ;
    `flcli info` affiche cette orientation.
  - `_S` : R métal, G brillance (rugosité = 1 − G), B émissif, A occlusion des reflets. Le B est
    certain (il allume exactement les LED et emblèmes). G est une brillance et non une rugosité :
    il est plus fort sur l'œil (231) que sur la peau (189), faible sur les tissus TR (75), et
    très fort sur la combinaison VS, satinée en jeu (240). R et A restent une interprétation PBR
    cohérente à l'œil (lire R comme une simple intensité des reflets délave les casques peints).
  - Le relief de détail (`_DS` + cubemap de motifs) se répète sur UV1 autant de fois que le dit le
    paramètre flottant `-560293637` du matériau (`forgelight::slot::DETAIL_REPEAT`) : 40 sur les
    tenues et les véhicules, 6 sur un petit objet de décor. Sans lui, un seul motif couvre tout
    le corps et dessine de grandes taches.
  - **Armures Auraxium** (matériaux `AuraxiumCharacter` et `AuraxiumCharacterRigid`, technique
    `AuraxiumOpaque` de `Character.efb`, d'après son désassemblage, dans sa version haute qualité :
    celle des personnages avec relief de détail, n° 8 et 11 de l'effet ; la version basse, n° 7 et
    10, lit le bruit une seule fois pour tout le modèle et n'a pas de relief) : là où le canal B du
    relief le dit (le masque du camouflage ; ces armures ont `medium_slate_blue.dds` pour relief,
    donc partout), la couleur vient de la table `AurLookup` (`Auraxium_3.dds` TR, `Auraxium_2.dds`
    NC, `Auraxium_VS.dds`), lue selon le reflet de la vue sur la normale géométrique : en U son
    accord avec la direction avant du modèle (`Forward`), en V avec la direction de la caméra. Face
    à la caméra, c'est le haut de la table, noir ; vers les bords, ses flammes. Un bruit 3D
    (`perlinNoise3D_Equalized`), lu à la position du point dans le modèle au repos (/
    `auNoiseScale`) et qui dérive le long de la direction avant, décale la table point par point en
    ondulant avec le temps (`auNoiseDriftSpeed`, `auNoiseBoilSpeed`, `auColorShiftStrength`,
    `auBlackShiftStrength`) : le marbré. La table relue 1/64 de bruit plus loin le long de la
    tangente et de la binormale (vues de la caméra) donne le relief en vagues (`auBumpStrength`),
    qui remplace celui de l'armure. L'alpha de la table règle le métal (`auMetallicMin`/`Max`), la
    brillance (`auSmoothnessMin`/`Max`), les reflets des parties non métalliques
    (`auDielectricMin`/`Max`, rendus ici par l'occlusion des reflets) et l'émissif
    (`auEmissiveScale`, `auEmissiveSlope`). Cet émissif garde la couleur de la table, presque noire
    là où il s'allume : le rehaussement de teinte des LED du studio n'y est pas appliqué (il virait
    au rouge, bleu ou violet vif, avec les blocs de compression de la table en marches). La
    décalcomanie reste par-dessus. Aucune armure ne change les valeurs par défaut de l'effet ; les
    armes Auraxium (même matériau `AuraxiumCharacter`) en donnent à chacune (`auEmissiveScale`,
    `auEmissiveSlope`, `auBumpClean`…), lues par leur nom.
  - **Garnitures Auraxium des véhicules** : deux autres effets du jeu font le même calcul, avec
    les mêmes réglages et les mêmes défauts ; seule change la part de la surface couverte.
    `Auraxium.efb` (matériaux `AuraxiumRigid` et `AuraxiumSkinned` : Prowler, Sunderer, Liberator,
    Magrider…) couvre toute la pièce, sans couleur de base. La technique `AuraxiumOpaque` de
    `Vehicle.efb` (`AuraxiumVehicle` et `AuraxiumVehicleRigid` : Galaxy, Lightning, quad…) prend le
    canal B du relief ramené de 0,5..1 à 0..1, sans ses 10 % les plus bas. Le dôme des Biolabs
    (`FacilityBioLab_Shield2_LOD0.dme`, matériau 0, `AuraxiumRigid`) a pour table `gold.dds`, une
    seule couleur or d'alpha 1 : ses nervures sont en métal doré, brillant, sans émissif.

- **Chenilles des chars** (`TankTread.efb`, décompilé) : un matériau ordinaire (couleur, relief,
  `_S`) dont la coordonnée u (UV0) glisse de `dot(UVsPerMeter0..3 × g_MetersPerSecond, couleur du
  sommet)`. La couleur des sommets, la même sur toute la chenille, choisit les canaux : (1, 1, 1, 1)
  sur le Prowler, (0, 0, 0, 1) sur le Lightning et le Vanguard, (0,71, 0,71, 0,71, 1) sur le
  Colossus. Le matériau ne donne que `g_MetersPerSecond` = (1, 1, 1, 1) : le moteur y met en jeu
  une distance (le shader ne lit pas le temps), dans une unité inconnue. `UVsPerMeter` vaut 0,2
  (0,75 sur le Vanguard) alors que les chenilles déroulent 0,29 (Prowler), 0,76 (Lightning), 0,35
  (Vanguard) et 0,44 (Colossus) UV par mètre : le studio mesure ce taux sur le brin du bas
  (`forgelight::model::tread_rate`, du/dz médian de ses arêtes, u croît vers +z sur les quatre) et
  le multiplie par la distance parcourue le long de l'axe +z de l'acteur (`scene::track_distance`).
  Les variantes `DeRes` (apparition) et `Stealth` (camouflage furtif) de l'effet ne sont pas
  portées.
- **Rubans des effets** (`TrailParticleEmitter`, décompilé : un vertex shader, 32 variantes de
  pixel shader) : les rubans des `.fxd` (module 101). Le module porte la variante (u32 +0xa4 :
  bit 0 fondu contre le décor, 1 fondu près de la caméra, 2 fondu entre deux images, 3 éclairé)
  et, à la suite, les quatre réels de `g_options` : +0xa8 effacement vu dans l'axe (1 ou 0),
  +0xac fondu contre le décor en demi-largeurs du ruban, +0xb0 et +0xb4 distances (m) où le ruban
  est opaque et transparent près de la caméra ; +0xa0 `g_scattering` (0,8 à 1). Couleur et
  masque sont lus en sRGB et prémultipliés par leur alpha ; non éclairé, le ruban est divisé par
  mix(point blanc, 1, `Scattering`). Éclairé, sa normale vient de la carte +0x80 (dépliée deux
  fois, ×2 − 1, comme dans le shader) dans le repère du ruban, et le soleil est enveloppé :
  ((n·l + s) / (1 + s))^(1 + 3s), plus le ciel. Le gain (`Brightness`) multiplie aussi la
  lumière reçue. Seuls les effets portés (véhicules, armes, jetpacks, projectiles) emploient ces
  rubans : le décor des cartes n'en joue aucun.
- **Emplacements de texture** : chaque paramètre de texture du DMAT a un hash, identique au
  `semanticHash` des alias de texture des `.adr`. Sur les matériaux de personnage : couleur
  `-1295769314`, relief `789998085`, brillance `67211600`, choix du relief de détail (`_DS`)
  `1716414136`, motifs de détail `-125639093`, décalcomanie `-305773271`, camouflage
  `-1880953979` (constantes `forgelight::slot`). `flcli info` les affiche.
- **Jeux d'UV des personnages** : UV0 pour l'atlas partagé entre classes (`_C`, `_N`, `_S`,
  `_DS`), UV1 pour un dépliage complet du corps (le camouflage), UV2 pour la projection du
  décalcomanie (déborde de 0..1, centrée selon `DecalTintTranslations` de l'`.adr`).
- **Camouflage** : le masque est le canal B de `_N` (blanc sur la tenue, noir sur bottes, gants,
  ceinture, genouillères, emblèmes, et nul sur le visage). `_DS` n'est pas un masque de
  camouflage : son codage change d'une faction à l'autre ; il choisit sans doute le motif de
  relief de détail. Le jeu n'a pas de liste des camouflages (objets définis côté serveur) :
  le catalogue retient les textures nommées `*camo*` ou `*_TC`, hors décor et icônes. Le mélange
  exact du jeu est inconnu : PlanetStudio multiplie le motif par la luminosité de `_C`
  (rapportée à 0,2 en linéaire), ce qui garde plis et ombrage peints et assombrit le motif sur
  une tenue sombre. L'alpha des motifs (constant à 0,41 sur les camouflages par défaut) n'est pas
  utilisé.
- **Décalcomanie** : le carré 0..1 de UV2 tombe sur la face extérieure des épaulières (les
  deux côtés), et nulle part sur les casques. Tous les `.adr` lus la placent au centre
  (`xUvLocation` = `yUvLocation` = 0,5, échelle 1, rotation 0) : ce placement n'est donc pas lu.
  La texture se pose par son alpha. Toute la surface sans décalcomanie a ses UV2 repliées sur un
  coin exact du carré. Le jeu (shader `Character`) lit la texture avec une bordure transparente ;
  le studio annule l'opacité sur le bord du carré, car plusieurs textures (`decal_ACME_256.dds`)
  ont un liseré qui n'est pas transparent et qui teintait toute la tenue. `white.dds`, qui occupe l'emplacement sur les armures VS et
  les casques, est un carré blanc opaque : il est traité comme « pas de décalcomanie ». Le
  catalogue retient les `Decal_*.dds`, sans les variantes 32 et 64 pixels des icônes.
- **Ombres** : carte de profondeur 4096×4096 rendue depuis le soleil en projection
  orthographique, recalculée à chaque image. Elle est cadrée sur les os des personnages (position
  courante = matrice de skinning × position de repos), avec 40 cm de marge pour l'épaisseur des
  corps. Le plan lointain va 200 m au-delà, pour que le sol reçoive l'ombre. Filtrage 3×3 pour
  des bords doux. Contre l'« acné » d'ombre : biais de profondeur à la passe d'ombre, et décalage
  de 1,5 texel le long de la normale géométrique tournée vers le soleil. Le sol est un carré de
  200 m à la hauteur de la grille (y = 0), dessiné en noir avec pour alpha l'ombre reçue.
  Avec un décor, une seconde couche de la carte (tableau de 2) reçoit le décor seul, cadrée sur
  sa zone large ; les personnages gardent leur couche cadrée serrée (ombre nette). Le décor
  multiplie sa couleur par `1 − opacité × (1 − ombre perso) × soleil non masqué par le décor`.
- **Cartes (`.zone`, version 1)** : `ZONE`, version, six offsets absolus (écosystèmes, flore, murs
  invisibles, objets, lumières, inconnu), puis la grille du terrain (tuiles de 64 m ; Indar,
  Amerish, Esamir et Hossin font 128 × 128 tuiles, soit 8 192 m de côté). La section objets donne,
  par acteur (`.adr`), sa distance d'affichage puis ses instances de 57 octets : position,
  rotation et échelle (4 × f32 chacune), identifiant (u32), « pas d'ombre » (u8) et
  multiplicateur de LOD (f32). La rotation est en radians, x = lacet (autour de Y), y = tangage,
  z = roulis, composée comme `D3DXMatrixRotationYawPitchRoll` (Ry · Rx · Rz) ; les bâtiments
  faits de plusieurs pièces s'assemblent bien ainsi. La lecture tombe exactement sur l'offset des
  lumières pour toutes les cartes. Les noms des cartes ne sont dans aucun autre fichier : ils sont
  essayés directement (Indar, Amerish, Esamir, Hossin, VR, Tutorial, quickload).
  La section lumières donne un nombre (u32), puis pour chacune : nom et nom de teinte (chaînes :
  `PointLight_…`, `White`, `WarmLight`, `Orange`, `blue_ampstationlegs`, `WarpGateBlue`…), type
  (u16 : 1 ponctuelle, 2 projecteur), 3 octets à 0, position et rotation (4 f32 chacune, rotation
  comme les objets ; un tangage positif pointe le projecteur vers le bas), portée (m) et un second
  nombre lu comme l'intensité (0,12 pour un voyant, 1 pour une lampe d'arche, 2,8 à 4 pour un
  grand projecteur), couleur (A, R, V, B), 5 octets, cône (4 f32 : angles entiers intérieur et
  extérieur en radians, exposant ; π/4, π/3, 1 par défaut sur les ponctuelles), une chaîne vide
  et un identifiant (u32). La lecture finit exactement sur l'offset suivant (7 166 lumières sur
  Amerish, 4 712 ponctuelles et 2 454 projecteurs).
  La section écosystèmes donne, pour chacun : numéro, nom, textures de détail `_cnx` (couleur,
  normale X dans l'alpha) et `_sbny` (normale Y dans l'alpha), répétitions par tuile de 64 m,
  force du mélange, spéculaire et lissé min/max, matériau physique (`grass`, `rockgrey`…), puis
  ses couches de flore (densité, échelles, pente, altitudes, nom, teintes). La lecture tombe
  exactement sur l'offset de la flore pour les quatre continents.
- **Vue d'ensemble** : `<carte>_Tile_<a>_<b>_LOD<n>.dds`, tuiles de couleur du terrain (256 px),
  LOD 0 = 256 m … LOD 3 = 2 048 m. `a` suit le z du monde et `b` le x ; dans une tuile, les
  colonnes suivent z et les lignes x croissant (la ligne 0 au x minimal). Ce repère a été vérifié
  en superposant les objets de la carte aux bâtiments peints sur les tuiles.
- **Textures des décors** : sur les matériaux `Structure`, la liste des textures contient aussi
  des textures de détail (`Shared_MetalSurface_*_C.dds`) ; la couleur, le relief et la brillance
  sont donc pris dans leur emplacement (mêmes hash que les personnages) avant de deviner par le
  nom. Les textures du décor sont limitées à 1 024 px (mips supérieurs ignorés).
- **Décors du Biolab** (`forgelight/src/lib.rs`, `load_dme`) : plusieurs modèles ont gardé des
  textures enneigées d'Esamir (variante d'alias « Default1 », sans doute un reste d'Auraxmas :
  il existe un `MutatedTrees_01_AURAXIMAS_Lod0.dma`). Hors d'Esamir, une couleur `Esamir_*` dont
  le relief appartient à une autre famille est remplacée par la couleur assortie au relief
  (`FacilityBioLab_Dirt_C`, `MutatedTrees_Bark_C`), et une texture `Esamir_*` qui a une
  variante `_NoSnow` prend celle-ci (lierre). Les feuilles des grands arbres
  (`Flora_TallTree_01`) n'ont pas de couleur propre : la forme est le canal B de
  `TallTree_Leaves_S` et la couleur vient des teintes du `.adr` (violet, jaune). Le studio compose
  donc `TallTree_Leaves_C.dds` (`MASKED_FOLIAGE`) ; les nuances sont une approximation. Les
  maillages `Invisible` ou `OcclusionModel` (volumes de collision, qui faisaient des plaques
  grises sous les arbres mutants) et `Designer` sans texture ou peints de la couleur de
  remplissage `medium_slate_blue.dds` (occluders des bâtiments de cour
  `Common_Structures_CourtyardBuilding_A_Occluder*`, qui bouchaient les fenêtres d'un panneau
  lavande) ne sont pas dessinés.
- **Ciel (`sky_<carte>.xml`)** : absent de la namelist, retrouvé par son nom. La section `<Dome>`
  liste par heure la texture du dôme (`sky_Indar_Dome_1200.tga`…, 128 × 256, équirectangulaire :
  zénith en haut, horizon au milieu). Hossin et VR reprennent les dômes d'Indar ;
  Esamir a les siens. Sans fichier (quickload), le ciel d'Indar sert de repli.
  **Amerish** : la table des terrains (`ObjectTerrainData`) cite `sky_amerish.xml`, un ancien
  ciel (dômes d'Indar, brouillard gris-blanc dense, étalonnage neutre) qui délavait tout le
  décor. Le jeu live affiche en fait un ciel de `data_x64_0.pack2` au nom inconnu (hash
  `0x3490E7B6CF249CF5`, identique à `sky_searhus.xml`) : dômes `sky_amerish_dome_*`, lune et
  étoiles de `amerish_starfield.xml`, tables `amerish_colorkey_*` (sarcelle la nuit, rouge
  écrasé), pas de brouillard le jour et un voile léger (1 575 m, 0,25). Les captures de nuit
  du jeu (grosse lune bleutée à cratères, ombres sarcelle) n'existent qu'avec lui ; le studio le
  charge pour Amerish. Son cycle est décalé de 12 h (lune haute à 12 h du fichier, soleil à
  0 h) : l'heure du studio y est avancée de 12 h, si bien que 13 h reste le plein jour.
  Sa nuit est calée sur des captures du jeu live : le sol éclairé par la lune y correspondait,
  mais le ciel sortait bien plus clair. Dans le jeu, le haut du ciel n'est que le noir relevé en
  sarcelle par `amerish_colorkey_night` : le dôme, son horizon (brouillard, voile), les nuages et
  l'air éclairé (rayons) sont donc ramenés à ×0,1 en pleine nuit, les astres (lune, étoiles) à
  ×0,4, en proportion de la force de la lune (×1 au soleil de midi). Le bas du dôme n'est
  ramené qu'à ×0,5 (dégradé jusqu'à 37° de hauteur, brouillard lointain compris) : la lueur
  sarcelle au-dessus des crêtes, plus claire que le zénith, comme dans le jeu. Avant/après, ciel
  (20, 84, 130) → (3, 42, 76) pour (0, 35, 67) dans le jeu, lune (73, 188, 221) →
  (55, 170, 206) pour (70, 161, 194). La texture du disque (`esamir_planets.dds`) est presque
  unie (211 à 222 en sRGB) alors que la lune du jeu montre des cratères bien marqués : son
  contraste est accentué (exposant 6 autour de la valeur médiane), ce qui donne l'écart des
  captures entre taches et fond (vert de 149 à 190, 136 à 185 dans le jeu).
  Les fonds d'étoiles sont toujours dessinés derrière les autres astres (Amerish et Nexus leur
  donnent `Depth` −2, ce qui les aurait mis devant la lune), et la nuit le disque de la lune cache
  le ciel derrière lui comme les planètes.
  `<SunLight>` donne la lumière par heure (`Direction` : `Heading`, `Pitch` ; `Color` : RVB et
  `Brightness`, environ 12 à 14 en plein jour, 2 à 5 la nuit). `<Fog>` donne la couleur, la
  densité par mètre qui décroît au-dessus d'un plancher (`Distribution` : `Density`, `Gradient`,
  `Floor`) et la distance où tout se fond dans le ciel (`FadeRange`). Les
  valeurs sont interpolées entre les heures (le cap par le plus court chemin).
  Le brouillard suit le shader `fog` du jeu, désassemblé pour PlanetSideLocal : sa couleur vient
  d'une sonde du ciel (dôme, relief `<Probe>`, brume elle-même, voir `environment::from_sky`) et
  du soleil diffusé. Ce shader ne lit ni `Range` ni le voile `<Haze>` de `<Post>` : le studio ne
  s'en sert plus.
  La section `<Post>` donne l'exposition et l'étalonnage, que le studio applique avec « Étalonnage
  du jeu » (post-traitement) :
  - `<Exposure WhitePoint>` : 11,3 en plein jour sur Indar, 4,8 à l'aube et au coucher, 4,5 la
    nuit. Comme dans le jeu (ses shaders d'éclairage divisent la lumière par `g_whitePoint`),
    le studio divise la lumière par ce point blanc, une fois ramenée aux unités du jeu (une
    intensité 1 du studio vaut 12). Il applique ensuite la courbe du `tonemap.fx` du jeu. Elle
    porte sur le logarithme de la luminance, `x = 0,4 log2 L`, et vaut
    `0,5 + 0,5 x / (1 + |x|^p)^(1/p)`, avec p = 3 dans les ombres et 4,5 dans les lumières. La
    teinte est gardée ; au-dessus du gris, les couleurs chaudes glissent vers le jaune, puis
    vers le blanc avec x². Le point blanc fait donc office d'exposition : bas la nuit, il
    éclaircit l'image.
  - `<ColorGrading>` : tables `colorkey` par heure (RGB, 256 × 16 : x = tranche de bleu × 16 +
    rouge, y = vert), mêlées entre deux clés. Sur Indar, `colorkey_mildcontrast.tga` de 8 h à
    19 h 30 (courbe en S légère : −0,04 dans les ombres, +0,02 dans les lumières) et
    `colorkey_identity.tga` la nuit ; Amerish, Esamir, Hossin et Nexus ont leurs tables
    d'aube, de midi, de coucher et de nuit. Lues en trilinéaire sur l'image encodée sRGB.

  Le bloom, l'occlusion et les reflets de l'objectif (`<Lens>`) de cette section ne sont pas lus.
  La saleté de l'objectif de `<Lens>` (`DirtLayer1`, `DirtLayer2`, `DirtNoise` : disques flous
  et granuleux, éclairés par le bloom) est reproduite par le réglage « Saleté de l'objectif »
  du post-traitement, avec les valeurs d'Indar (les mêmes sur tous les continents, à l'intensité
  près), sans lire le fichier. Comme dans le shader `LensEffects` du jeu, la saleté prend aussi
  la lumière du ciel dans la direction du regard (`SkyStr` 0,4) et se pose sur l'image avec
  l'opacité saleté × `Alpha` (0,2) : les disques restent visibles dans les scènes sombres, la
  nuit, loin de toute lumière. Le studio lit sa lumière du ciel (harmoniques sphériques) aux
  quatre coins de l'image et interpole entre eux, comme le jeu avec sa sonde du ciel.
  `<Dome>` donne aussi, par clé, une correction d'exposition du dôme (`EvComp`) : −2 IL à 7 h,
  +1,2 IL à 13 h, +2 IL à 21 h sur Indar. Comme le shader `SkyDome` du jeu, le studio éclaire
  chaque texel du dôme de 2^(16 a − 8 + `EvComp`), où `a` est l'alpha de la texture, un exposant
  HDR propre à chaque dôme : +3,7 IL pour le midi d'Indar, +4,2 IL pour le jour d'Amerish,
  +2,8 IL pour celui de Hossin, −2,3 IL pour la nuit d'Indar, jusqu'à −5 IL pour les nuits
  d'Amerish et d'Esamir. C'est cet alpha qui assombrit la nuit et qui met Esamir et Nexus
  (`EvComp` de 5,5 et 4,3 IL à 13 h, pour un alpha bas) à la même échelle que les autres cartes.
  Le tout s'applique au dôme, à son horizon (brouillard, voile), à ses reflets et à la lumière
  ambiante du ciel, relativement à un midi d'Indar inchangé (×1,23 : 0,9 IL sous l'`EvComp`, calé
  sur des captures du jeu). Le jeu fond les dômes l'un dans l'autre, alpha compris ; le studio
  aussi.
  `<Includes>` cite deux fichiers partagés entre cartes (Hossin, Oshur, le tutoriel et la VR
  reprennent les étoiles d'Indar ; Amerish, Esamir, Koltyr et Nexus ont les leurs) :
  - `<carte>_starfield.xml`, `<Satellites>` : chaque astre est un carré texturé (case `UVs` d'un
    atlas comme `esamir_planets.dds`) dans la direction `Orientation` (`Yaw` = cap, `Pitch` =
    hauteur, même repère que le soleil), de largeur `Size` en tangente de l'angle (0,075 pour le
    soleil, 0,65 à 0,85 pour la grosse planète), teinté par `Color` × `Brightness` (ramenée à 12
    = couleur telle quelle). `<Sun/>` marque le soleil ; `Depth` donne l'ordre de dessin. Les
    fonds d'étoiles (`indar_starfield01.dds`, `Size` 3, texture répétée 8 fois) sont ajoutés au
    ciel, avec une luminosité au carré pour qu'ils s'éteignent le jour (le jeu les noie dans
    l'exposition du ciel clair, que le studio ne reproduit pas). Les planètes aussi s'ajoutent
    au ciel : la lumière de l'atmosphère est devant elles, si bien qu'en plein jour elles sont
    pâles et jamais plus sombres que le ciel (la grosse planète d'Indar, basse sur l'horizon toute
    la journée, faisait sinon un dôme noir). Elles ne cachent le fond qu'à la tombée de la nuit,
    d'autant plus que le soleil est faible ;
  - `<carte>_Clouds.xml`, `<Clouds>` : `DensityTexture` (`sky_<carte>_clouds.dds`) contient trois
    formes de cumulus (R, G, B) et un voile de stratus (A), mêlés par `TextureDensityWeights`, avec
    `CumulusContrast` (exposant), `CumulusTiling` et `StratusTiling` (répétitions),
    `CumulusScroll` (défilement) et `Color`. Le studio projette la texture sur un plafond plat,
    la lit en bicubique (sinon le contraste fait ressortir la grille de ses pixels, très
    agrandis), et éclaire les nuages par le soleil courant. `SilverLining` et les réglages
    d'animation interne (`CumulusAnimation*`) ne sont pas repris.
    `ShadowAlpha` règle l'opacité de leur ombre au sol (`g_cloudShadowAlphaPower` du shader
    `globalLight`, dans sa variante `HighQualityLighting`) : 0,6 à 0,7 sur Indar, 0,4 sur Amerish,
    nulle la nuit sur Esamir. Le jeu remonte du point éclairé vers le soleil jusqu'au plafond des
    cumulus (1 000 m), y lit la densité déjà pesée (shader `CloudBlend`), la multiplie par 4 puis
    par `ShadowAlpha`, et n'en retire que la lumière directe du soleil.
- **Terrain (`<carte>_<a>_<b>.cnk<n>`)** : en-tête `CNK<n>`, version, taille décompressée,
  taille compressée, puis un flux compressé. Ce flux est du **LZHAM alpha 8** (2012) dans une
  enveloppe zlib : `5E D1` = méthode 14 (LZHAM), fenêtre de 2^20 octets, somme de contrôle %31
  juste. La version 1.0 de LZHAM (2015) n'est pas compatible. Viennent ensuite 2 bits de
  configuration (`00` : codes de Huffman, mise à jour normale des tables), puis les blocs.
  `lzham.rs` traduit le décodeur de référence (codeur arithmétique binaire sur 11 bits, codes
  préfixes quasi adaptatifs, 64 tables de littéraux selon les deux octets précédents) ; la somme
  Adler-32 finale est vérifiée. Un chunk de 3 Mo se décompresse en 20 ms environ.

  Une fois décompressé (niveaux 1 à 5), le chunk contient :
  - 4 textures, une par quart : couleur (`ColorNX`, DDS 512 px, normale X du monde dans l'alpha),
    spéculaire (`SpecNY`, normale Z du monde dans l'alpha ; `flcli normales` : cos moyen 0,96 à
    0,99 avec les normales du maillage) et 4 petits blocs : les numéros des écosystèmes présents
    sur chaque tuile de 64 m du quart. Faute de carte de mélange (voir `.cnk0`), le studio y prend, par quart, l'écosystème de sol et celui
    de roche les plus présents (les premiers de chaque liste comptent davantage) ;
  - une grille de hauteurs (4 × 65 × 65) ;
  - des indices (u16), des sommets de 12 octets (x, y de 0 à 64 dans le quart, hauteur lointaine
    et proche en 1/32 m, couleur) et un lot de rendu par quart.

  Un chunk de niveau n couvre 4 · 2^(n-1) tuiles de 64 m, avec un sommet tous les 2^n m. Le
  repère a été trouvé en essayant toutes les combinaisons (axes, ordre des quarts, sens) et en
  gardant celle où arbustes et rochers tombent sur le sol (`flcli terrain` : écart médian de
  0,9 m sur Indar, 1,25 m sur Hossin, contre 2,7 m et plus pour les autres combinaisons).
  - Dans le nom, `a` suit le z du monde et `b` le x.
  - Le quart 0 est au coin minimal, le 1 vers +z, le 2 vers +x, le 3 vers +x +z.
  - Dans un quart, x et y des sommets suivent x et z du monde.

  Le studio découpe le terrain en cellules de 512 m. Chaque cellule vient entièrement du `.cnk1`
  (dans le rayon) ou du `.cnk3` (au-delà), sans recouvrement. Le `.cnk0` sert à la flore du
  sol (voir plus bas).
  Pour que les quarts de 128 m ne se voient pas :
  - chaque quart a sa propre texture, lue sans boucler (`ClampToEdge`) : en répétition, le
    filtrage mêlait le bord opposé de la texture et traçait une fine ligne sombre sur chaque bord ;
  - une jupe verticale (12 m sous les quarts proches, 40 m sous les lointains) pend sous les
    arêtes de bord : le terrain proche (un sommet tous les 2 m) et le lointain (8 m) ne tombent
    pas l'un sur l'autre, et le ciel passait par les fissures ;
  - les normales des sommets communs à deux quarts sont moyennées ;
  - le détail des écosystèmes s'estompe près des bords dont le voisin a un autre détail.
- **Flore du sol (`<carte>_<a>_<b>.cnk0`)** : même enveloppe que les autres chunks (`CNK0`,
  LZHAM alpha), 4 × 4 tuiles de 64 m. Les plantes y sont déjà placées par le jeu (34,6 millions
  sur Hossin, 55 millions sur Amerish). Contenu décompressé :
  - 16 tuiles : rang x, y (absolus, en tuiles : x suit le z du monde, y le x), deux u32, puis
    leurs écosystèmes (numéro, puis une liste de plantes par couche de flore de l'écosystème),
    un index, une image DDS (mélange des écosystèmes, voir plus bas) et un dernier bloc (la liste
    des écosystèmes, dans un autre ordre, non utilisée) ;
  - un maillage fin du terrain : sommets par côté, grille de hauteurs (4 octets par point),
    indices (u16), sommets de 16 octets (x, z de 0 à 64 dans la tuile, hauteur lointaine et
    proche en 1/32 m, 8 octets) et un lot de rendu par tuile (jusqu'à 5 120 triangles).
  - Une plante = position compactée (u32) + teinte (octets B, V, R, A, comme une couleur
    Direct3D). Bits 0 à 13 : le triangle de la tuile ; bits 14 à 22 et 23 à 31 : coordonnées
    barycentriques sur 512 (leurs histogrammes décroissent en ligne droite et sont corrélés à
    −0,5 : u + v ≤ 1). `flcli flore` vérifie le repère contre le `.cnk1` : écart médian 0,00 m
    sur Hossin (3,3 m à 90 % avec les axes échangés) ; les nénuphars, limités à 0 à 4 m
    d'altitude, y tombent tous sauf 14 sur 1,76 million.
  - Le `.zone` donne, par écosystème, ses couches (densité, échelle min/max, pente, altitude,
    alpha min, nom de la plante, teintes) et, dans sa section flore, le modèle (`.dme`) et la
    texture de chaque plante. Le jeu tire le cap et l'échelle de chaque plante ; le studio les
    tire de sa valeur compactée (stable d'un chargement à l'autre), dans les bornes de la couche.
  - **Carte de mélange** d'une tuile : DXT5 (DXT1 quand la tuile a quatre écosystèmes ou moins),
    64 px pour 64 m. L'écosystème 0 de la liste de la tuile fait le fond ; R, V, B, A sont la
    présence des écosystèmes 1 à 4, peints l'un sur l'autre dans cet ordre (canaux sans
    écosystème à 0 ; l'alpha d'une DXT1 vaut 255). Les lignes suivent le x du monde, les colonnes
    le z. Vérifié avec la flore (`flcli melange`) : sous les plantes d'un écosystème, son canal
    vaut environ 230 sur 255 et les autres restent bas (herbe verte : A ≈ 150 ; roche : B ≈ 200).
    Le studio assemble les quatre tuiles d'un quart de 128 m en une carte de 128 px, lue sans
    déborder d'une tuile sur l'autre (les canaux n'y désignent pas les mêmes écosystèmes), et
    range les détails de tous les écosystèmes employés dans deux tableaux de textures (couleur
    rapportée à sa moyenne et hauteur de mélange ; relief).
  - Matériau `FloraModel` : couleur (atlas) multipliée par la teinte de la plante là où le masque
    `_TM` est blanc. La teinte passe au GPU dans la ligne w (inutilisée) de la matrice de
    l'instance.
- **Anticrénelage** :
  - MSAA : les échantillons sont résolus par le post-traitement, en moyenne pondérée par
    1 / (1 + luminosité). Une moyenne simple en HDR, écrêtée ensuite à 1, gardait un bord
    crénelé partout où un côté dépasse 1 (ciel clair, émissifs, reflet du soleil). 2× et 8× ne
    sont proposés que si la carte les accepte pour `Rgba16Float` et `Depth32Float` (fonction
    `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` demandée à la création de l'appareil) ;
  - feuillages : « alpha to coverage » sur les pipelines opaques. L'alpha est aiguisé sur un
    pixel (`(a − 0,5) / fwidth(a) + 0,5`), donc la découpe reste nette de près mais ses bords
    sont répartis sur les échantillons MSAA. L'alpha est aussi renforcé de 10 % par niveau de mip
    (4 au plus) : les mips moyennent l'alpha, et un arbre lointain se dégarnissait. Plus fort,
    le renfort fait ressortir les bords colorés (souvent cyan) des textures de feuillage ;
  - reflets : la variance de la normale entre pixels voisins (`dpdx`, `dpdy`) élargit la
    rugosité (Kaplanyan et Tokuyoshi, noyau borné à 0,18) ;
  - FXAA : version compacte de celui de Timothy Lottes, sur l'image finale (copie intermédiaire
    sRGB), en luminosité perceptive ; les zones peu contrastées ne sont pas touchées.
- **Eau (qualité haute)** : six vagues directionnelles de 0,9 à 9 m de longueur d'onde, animées
  par le temps de la timeline. Chacune s'efface quand sa longueur d'onde n'est plus que de
  quelques pixels au sol (sinon, moiré au loin). Le reflet vient du dôme du ciel de la carte
  (le panorama d'ambiance, 256×128, est trop flou), avec la part de Fresnel de l'ambiance ; un
  rayon renvoyé vers le bas par une vague est ramené juste au-dessus de l'horizon.
- **Eau des marais (`SwampWater`, effet `Water2013.efb`, technique `Swamp`)** : les noms des
  paramètres du matériau ont été retrouvés par leur hash Jenkins (constantes `forgelight::slot::WATER_*`) : `BumpMap1` (rides),
  `BumpMap2` (tourbillons), `Foam` et `FoamNormal` (bulles), `Overlay` (algues), `Tint`
  (0,18 / 0,18 / 0 : olive sans bleu), `WaterTiling` (0,8), `FoamDepthBias` (0,14). D'autres
  (90, 14,185, 0,008…) restent anonymes. Le maillage `Hossin_Props_Water_LOD0.dme` est un plan
  de 1 024 m posé 122 fois sur la carte, à des hauteurs différentes. Dans `Algae_OC`, RGB est la
  couleur des algues et A l'eau libre (blanc) ou couverte (gris, 73) ; les deux sont corrélés à
  −0,92. Les reliefs sont en DXT5nm (X dans A, Y dans G) sans le suffixe `_N` : ils sont lus en
  linéaire. Le studio répète les textures en mètres (algues 9 m, bulles 2,5 m, rides 3,1 et
  4,7 m, tourbillons 7,3 m, calés à l'œil sur des captures du jeu), teinte les algues par
  `Tint` à mi-force (×2,2 en linéaire : vers sRGB 112 / 119 / 60 au soleil de midi, comme en
  jeu), leur donne une rugosité de 0,6 et le relief des bulles, et laisse à l'eau libre les
  rides, les tourbillons et 60 % du reflet (eau trouble). Les ronds sont procéduraux : une case
  de 4 m sur deux fait naître un rond toutes les 3,5 à 8,5 s en un point tiré au hasard ; il
  s'élargit à 0,7 m/s (crêtes de 0,2 m) et s'éteint en 3 s. Les effets placés par le jeu
  (`Hossion_Water_Ripple`, `_Bubbles`, `_Flies`, `_Fishswarm`, 15 en tout) ne sont pas lus.
- **Transparence de l'eau** (`water.wgsl`) : les trois matériaux d'eau des cartes (`Water`,
  technique `Ocean` ; `StreamWater`, `Stream` ; `SwampWater`, `Swamp`) sont des techniques de
  l'effet `Water2013.efb`, dont les shaders DX11 sont dans les archives (sans nom, voir
  `flcli magic`). Le jeu dessine l'eau en différé, en plusieurs passes : `WaterDepth` (hauteur
  d'eau d au-dessus du fond vu à travers : écart des deux points projeté sur la verticale),
  `Subsurface` (couleur sous l'eau : `Tint`, caustiques, éclairage du fond), `Normal` (la surface,
  écrite dans le G-buffer avec un alpha) et `Distortion` (réfraction). L'alpha de la surface vaut
  sat(8 d) · min(0,75 + 0,01 d + couverture, 1) : la même formule pour les trois, la couverture
  étant les algues (marais) ou l'écume du bord (océan). Le studio dessine l'eau après l'opaque,
  sans écrire la profondeur, et la mélange au décor avec cet alpha, d tiré de la profondeur de
  l'image (comme les champs de force). La couleur de l'eau suit la passe `Subsurface` (mer et
  rivières ; les marais gardent leur rendu) : en sRGB, 0,65 × `Tint` (gris 0,15 pour les
  rivières) plus 3,5 × c² (c⁴ pour les rivières), c étant le produit de deux couches de
  `Caustics` posées sur le fond (× 0,05 / profondeur × `WaterTiling`, qui défilent de
  `TexScrollU1`/`V1`), éclairée par le soleil plus `Ambience` et éteinte au-delà de
  `LightScattering` m de fond. En mer s'y ajoutent les éclats (deux couches de `Caustics` sur les
  UV, puissance 4,5 × 10 000) et l'écume : `Foam` sur les UV (× `WaterTiling` × 0,01 ×
  `FoamUVScale`), en part min(1,5 (1 − sat(d − `FoamDepthBias`))^`FoamFallOff`, 1), réduite au-delà
  de 15 m de la caméra, et comptée dans l'alpha. Les noms de ces réglages du matériau ont été
  retrouvés par leur hash Jenkins (`flcli info` les affiche). Différences : le fond est supposé
  plat pour l'éclairage (le jeu lit sa normale), un bruit calculé remplace la texture de bruit
  du moteur, les éclats et l'écume des rivières (sur `water_caustic`, gris presque uni, et une
  écorce) ne sont pas repris. Avec les réglages des cartes, l'écume ne couvre que les
  8 premiers centimètres de fond : un liseré sur les berges raides.
- **Réfraction de l'eau** (`water_refraction`, passes `Distortion` de `Water2013` et `distortion`
  qui l'applique) : le jeu tire un décalage de l'image de deux lectures du relief `CausticsNM`
  (× 5 et × 40 sur `WaterTiling`² × 0,0035 × les UV, ou la position dans les marais, défilant de
  `TexScrollU1`/`V1` × 0,001 par seconde), mélangées à 9,99, ramenées à
  ((x · 2 − 1) · 3 − 0,5) · 0,0002, réduites sous l'écume et les algues, éteintes au-delà de 30 m
  de la caméra et multipliées jusqu'à 10 sous 5 m. Il ajoute direction × sin(longueur · π / 2) à
  un tampon vidé à 0,5, que la passe finale relit × 2 − 1, puis relit l'image décalée d'autant ×
  diagonale / 16 pixels, là où le point décalé est lui aussi de l'eau. Le studio copie la scène
  avant de dessiner l'eau, relit cette copie au point décalé s'il est derrière la surface, et
  ajoute l'écart au mélange. Quelques pixels au plus, près de la caméra : l'effet se voit surtout
  quand l'eau bouge (timeline en lecture, qualité « Eau » haute).
- **Sillage dans l'eau** (`wake.rs`) : pour chaque personnage (acteur racine qui a des os
  `L_ANKLE` et `R_ANKLE`, 6 au plus), la position des chevilles est relue dans ses pistes aux
  instants passés, sans toucher à la pose courante (seules les chaînes d'os jusqu'aux
  chevilles sont évaluées). La hauteur de l'eau vient des instances des maillages d'eau du
  décor (point ramené dans le repère de l'instance, testé contre la boîte du modèle). Le shader
  reçoit, dans les globales, la traînée (30 points : tous les 0,125 s sur 2 s, puis tous les
  0,75 s jusqu'à 12 s) et 8 ronds émis tous les 0,35 s à des instants fixes de la timeline (sans
  cela, un rond garderait la même taille d'une image à l'autre), avec leur force selon la
  vitesse du personnage à cet instant. Chaque morceau de traînée donne l'eau brassée (largeur
  0,45 + 0,35 × âge m, décroissance exp(−âge / 1,6), réduite à 20 % à l'arrêt) et le chenal des
  algues (exp(−âge / 9)) ; un bruit de valeur animé fait les plaques d'écume, leur grain et les
  remous. Les ronds s'élargissent à 1 m/s (crêtes de 0,25 m). Un personnage est mouillé à moins
  de 1 m du milieu de ses chevilles, jusqu'à 8 cm au-dessus de l'eau, et jusqu'à 40 cm en
  courant.
- **Photos par tuiles** : au-delà de 4096 pixels de côté (image suréchantillonnée), l'image est
  découpée en tuiles d'au plus 4096 pixels, marges comprises. Chaque tuile est rendue avec une
  projection décentrée (une matrice d'échelle et de translation en coordonnées normalisées,
  composée avant la projection de la caméra) et une marge de 256 pixels tout autour, pour que
  l'occlusion, le bloom et la profondeur de champ voient leurs voisins. Seul le cœur est gardé,
  réduit puis recopié à sa place. Le cœur est un multiple du suréchantillonnage ; le vignettage
  et le grain sont calculés dans le repère de l'image entière. Les ombres sont cadrées sur les
  personnages, pas sur la caméra : elles ne changent pas d'une tuile à l'autre. La netteté d'un
  export suréchantillonné est appliquée après la réduction, sur le processeur (même calcul que
  le shader).
- **Étalonnage** (à l'assemblage) : exposition et balance des blancs en lumière linéaire (la
  balance garde la luminosité), rendu des tons, contraste autour du gris moyen (0,18) puis
  saturation, vignettage, grain. Le « filmique doux » est l'identité jusqu'à 0,6, puis une
  approche exponentielle du blanc à dérivée continue. ACES (approximation de Narkowicz) divise
  par 4 à 5 les tons très sombres : une scène de nuit demande alors +0,5 à +1 IL. Netteté :
  d'après AMD FidelityFX CAS, sur les 4 voisins, atténuée là où le contraste est déjà fort.
- **Reflets du soleil** : portage des shaders `SkyMask` et `flare` du jeu, que le jeu laisse
  éteints (`FlareColor` vaut 0 dans `materials_3.xml`, et aucun fichier de ciel ne le règle). Un
  masque au quart de la résolution garde le ciel (profondeur infinie) × cos⁴ de l'angle au soleil
  × (1 − r²/2), r étant la distance au centre de l'image, × les trois canaux indépendants du
  `noise.dds` 64 × 64 du jeu étiré sur l'écran (tiré ici texel par texel avec le même filtrage
  bilinéaire, pas lu dans le fichier) : c'est de là que viennent les couleurs. L'assemblage le
  lit ensuite le long d'une ligne depuis le pixel reflété par le centre, avec le pas du jeu
  (P = soleil − grossissement × (pixel − soleil), projeté en homogène, x et y échangés) et ses
  poids en triangle, × la lumière du soleil × l'intensité, × 1 − cos⁴ de l'angle au centre de
  l'image (rien au milieu). Le jeu lit 12 points, décalés d'anneau en anneau par son bruit :
  12 copies de l'horizon, visibles en cercles nets. Le studio lit 32 points sur la même plage,
  même triangle, au décalage moyen du bruit : la limite continue du même filtre. Le
  grossissement (`g_flareZoom`) et la couleur sont réglés par le moteur du jeu, dont les valeurs
  sont inconnues : ce sont ici des réglages. Coupés dans les photos en plusieurs tuiles (les
  lectures traversent toute l'image).
- **Profondeur de champ** : rayon du cercle de confusion = flou × |1 − mise au point / distance|
  (lentille mince), borné à 1,5 fois le flou de l'infini. Chaque pixel moyenne 48 points d'une
  spirale tournée au hasard dans son propre cercle ; un point dont le cercle n'atteint pas le
  pixel n'y participe pas (un personnage net ne bave pas sur le fond). Le cercle d'un pixel est le plus net de ses
  échantillons MSAA : le contour d'un personnage net garde son anticrénelage. Les points sont lus
  entre les pixels (bilinéaire), puis chaque pixel flou est moyenné avec ses voisins aussi flous,
  sur un demi-écart entre points (16 lectures) : plus de grain en damier sur les petites lumières
  du fond, et un voisin net n'y entre pas. Limite : un premier plan
  flou ne déborde pas sur un sujet net derrière lui. L'occlusion est appliquée avant le flou.
- **Flou de mouvement** (shaders `motionBlur` et `motionFixup`, décompilés) : comme dans le jeu,
  le décor tire sa vitesse de la caméra (sa profondeur reprojetée par la caméra du début de la
  pose ; le ciel, point à l'infini, ne suit que sa rotation). Les acteurs écrivent la leur dans
  une passe à part : chaque sommet placé avec les os de l'image et avec ceux du début de la pose
  (la timeline évaluée plus tôt, sans toucher aux retouches non posées en clé), sous les deux
  caméras ; testée contre la profondeur de la scène, multiéchantillonnée puis résolue. Le flou
  suit celui du jeu : lectures de −¼ à ½ de la vitesse (plus loin devant que derrière), chacune
  pesée par sa vitesse dans la même direction moins la moitié de celle du pixel, en racines
  carrées comme l'encodage 8 bits du jeu, et seulement à la même profondeur (0,5 m) ; longueur
  bornée à 24 pixels d'une image de 1080 lignes, mélangée à l'image nette sous 12
  (saturate(longueur / 12)²). Un objet rapide ne bave donc pas sur le fond immobile. Le jeu lit 4
  points ; ici une lecture tous les 1,5 pixel (4 à 64) : 4 points espacés faisaient un moiré sur
  le tissu des tenues. La pose dure une image du jeu à 60 images/s × la force (0 à 2). Le
  `fogblur` du jeu, flou radial de sa carte de brouillard et des rayons du soleil, n'a pas
  d'équivalent : les rayons du studio se calculent pixel par pixel, sans carte à flouter.
- **Post-traitement** : la scène est dessinée en HDR (`Rgba16Float`), puis :
  - occlusion ambiante à demi-résolution, celle du jeu (shaders `ambientOcclusion` et
    `ambientOcclusionUpsample`, décompilés), à partir de la seule profondeur (relue dans la cible
    multiéchantillonnée) : normale reconstruite à partir des voisins, 24 points de l'écran sur la
    spirale du jeu (disque de 1/8 de la hauteur de l'image, au plus l'équivalent de 20 m),
    réfléchis selon un motif de 2 × 2 pixels, puis lissage de 4 lectures filtrées à l'assemblage.
    Comme dans l'éclairage du jeu, elle n'atténue que la lumière d'ambiance (ciel, reflets) :
    chaque passe de la scène écrit aussi, dans une seconde cible, l'ambiance qu'elle contient après
    le brouillard, qu'une surface translucide estompe de son alpha ; l'assemblage retire
    ambiance × (1 − occlusion) ;
  - bloom : extraction au-dessus d'un seuil de 1 (avec un genou progressif), 6 réductions
    (filtre « dual Kawase »), remontée en additionnant les niveaux ;
  - profondeur de champ (au choix) ;
  - flou de mouvement (au choix) ;
  - assemblage : couleur × occlusion + bloom, étalonnage, vers l'image finale sRGB (l'occlusion
    s'efface sur ce qui dépasse 1 à 2,5 : néons, LED, reflets vifs) ;
  - FXAA puis netteté (au choix).

  Sans effets, l'image est la même qu'avant, à l'anticrénelage près sur quelques bords, désormais
  moyennés en lumière linéaire. L'occlusion s'applique à toute la lumière, soleil compris (un
  choix courant en temps réel, plus simple que de l'isoler sur l'ambiance), et la grille et les
  gizmos sont dessinés avant elle.
- **Champs de force** (`forcefield.wgsl`) : shaders `ForceFieldColor`, `ForceFieldColor_planar` et
  `AdditiveGlow` du jeu, d'après leur désassemblage, avec les réglages du matériau et de la palette
  de l'acteur (`Mesh::params`). La lumière des éclairs est une radiance, divisée par le point blanc,
  alors que `ForceFieldOpacity` × `ShieldColor` est en unités de l'image. PlanetSideLocal, lui, ne
  fait pas cette division : ses éclairs sont une dizaine de fois plus lumineux. Les boucliers lisent
  la profondeur, dans une passe à part.
- **Brouillard au sol** (`ground_fog`, shader `GroundFog` du jeu, décompilé) : deux lectures du
  bruit 3D sur les UV (× `Scale`, × `DetailScale`, défilant de `ScrollU`, `ScrollV`), leur produit
  + `DepthImpact` × l'écart vertical avec le décor derrière (jusqu'à 1 m), × un fondu contre le
  décor, puis ÷ `PeakAlphaFromTexture`, adouci et élevé à `AlphaContrast`. Sa couleur est la sonde
  du ciel, très floue, dans la direction opposée à la position *du jeu* du point, normalisée : les
  positions monde du jeu sont absolues, c'est donc le ciel de l'horizon du côté du centre de la
  carte, presque uniforme sur la nappe. Le vertex shader relève la nappe d'un mètre. Le matériau de
  la nappe n'a pas `DepthImpact`, qui garde le 0,2 du shader.
- **Distorsion des boucliers** (`ff_distortion`, shaders `ForceFieldDistortion` et `_planar` du
  jeu) : la texture `DistortionTexture` n'est pas dans les matériaux ; l'en-tête de l'effet donne
  sa valeur par défaut, `noise` (`noise.dds`, bruit 64×64). Elle est lue deux fois sur les UV,
  défilant de `NoiseSpeed` × `DistortionSpeedV` et × `DistortionSpeedU` par seconde :
  (a − 0,5) · `DistortionScaleV` + (b − 0,5) · `DistortionScaleU`, éteint vers 100 m, ×
  `FadeModelMaterial` × le reflet rasant (nul face à la caméra, fort sur les bords et la face
  arrière des dômes). Le décalage passe par le même tampon que la réfraction de l'eau, et le studio
  le traite de même : copie de la scène (eau comprise) avant les boucliers, relue décalée là où
  le point décalé est derrière le bouclier. Jusqu'à une quinzaine de pixels avec les réglages par
  défaut (portes IFF) ; certains boucliers en ont 0 (bouclier parapluie).
- **Panneaux `Glow`** (`glow_bands` dans `render.rs`) : technique `EmissiveWith3Textures` du jeu.
  Trois textures (`Color1` à `Color3`), chacune sur son jeu d'UV, sont pesées par leur alpha, qui
  défile à part (`AScroll`n) : ce sont les impulsions. La somme se fait en valeurs sRGB, puis
  l'éclairage ajoute couleur × 2^(8 e − 4), où e est la somme des alphas.
- **Particules d'ambiance** : sans état ni calcul sur le processeur. Chaque particule est un
  carré instancié dont le shader déduit tout de son numéro et du temps : elle naît en un point
  tiré au hasard, vit quelques secondes (fondus d'entrée et de sortie), puis renaît ailleurs.
  Elle reste dans une boîte qui suit la caméra (position ramenée modulo la boîte), posée sur le
  sol pour le sable et la neige soufflée. Une particule plus petite que 0,7 pixel est grossie
  avec une opacité réduite d'autant, pour ne pas scintiller. Les grains de sable sont étirés
  sur le chemin parcouru en 1/30 s (flou de mouvement). Les pixels transparents des textures du
  jeu (souvent noirs) prennent la couleur moyenne de la forme avant le calcul des mips, sinon
  les particules lointaines auraient un liseré sombre.
- **Panoramas d'ambiance** : `<continent>_ambient_c.dds` (256×128, équirectangulaire) contient
  le terrain lointain ; son alpha masque le ciel, laissé noir. `<continent>_ambient_n.dds` donne
  les normales du terrain (RGB) et sa distance (A) ; il n'est pas utilisé. Le jeu ne fournit pas
  de ciel par continent : PlanetStudio reprend celui de `ambient_blue_dome.tga`, teinté près de
  l'horizon par la couleur des reliefs lointains. Le panorama est réduit à 9 harmoniques
  sphériques pour le diffus, et ses mips servent aux reflets selon la rugosité. Toutes les
  ambiances partagent une même exposition, calée sur le dôme : la neige d'Esamir éclaire plus
  que la forêt d'Amerish. Les `Sky_<continent>_colorkey_*.tga` sont des tables d'étalonnage
  des couleurs (16 tranches de 16×16), pas des ciels.


## Publier une version

Publier une version : mettre la version de `Cargo.toml` à jour, puis pousser un tag (`git tag v0.2.0`,
`git push origin v0.2.0`). Le workflow `.github/workflows/release.yml` compile, publie l'archive et
son empreinte.
