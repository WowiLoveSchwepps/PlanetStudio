# PlanetStudio : documentation technique

*[English version](technical.md)* · [Retour au README](../README.fr.md) · [Guide détaillé](guide.fr.md)

- [Outils en ligne de commande](#outils-en-ligne-de-commande)
- [Architecture](#architecture)
- [Formats décodés](#formats-décodés)
- [Détails des fonctionnalités](#détails-des-fonctionnalités)
- [Publier une version](#publier-une-version)
- [Site web](#site-web)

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
`--pov casque` filme depuis le premier modèle (`yeux`, `casque`, `epaule-d`, `epaule-g` ou `torse`) ;
`--pov casque,0.5` ajoute une stabilisation, de 0 à 1.
`--no-shadows` coupe les ombres et `--ground-shadow 0.4` règle l'opacité de l'ombre au sol.
`--actors-lit` empêche le décor d'ombrer les personnages (ils gardent le soleil sous les arbres).
Qualité : `--quality apercu|equilibre|final`, `--msaa 1|2|4|8`, `--fxaa`, `--no-specular-aa`,
`--flora-quality basse|haute`, `--water-quality basse|haute`, `--terrain-quality basse|moyenne|haute|ultra`,
`--shadow-quality off|low|medium|high|ultra`, `--brightness 1.2`, `--supersample 2`, `--bloom 1.5`,
`--ao 0.8`, `--ao-size 0.1`, `--no-bloom`, `--no-ao` et `--no-ssr` (capture : « Équilibré » sans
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
impose la hauteur du sol, `--recent DOSSIER` prend les cartes du jeu actuel, `--old-map` garde celle de 2019
et `--decor-shadow 300` la zone aux ombres précises (`--decor-shadow-far 0` retire les ombres
lointaines). `--sky-hour 21` choisit le ciel de la carte (heure de 0 à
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
répétable). Avec `auto` pour nom, c'est le trou de balle que le jeu laisse sur la matière touchée ; l'objet et
sa matière sont affichés. `--fire 0,1.4,30,5` fait tirer 5 coups à la première arme de la scène vers le point (x, y, z) du
studio, à partir de l'image 0 ; une cinquième valeur remplace la matière trouvée là (`METAL`…). L'instant montré
est celui de `--bake-frame` ou `--time`, et `--video` rend toute la rafale. `--throw 0,0,14` fait lancer une grenade au premier soldat à l'image 0, vers la
surface à la verticale du point ; `--throw 0,0,14,Weapon_NC_HandGrenade001.adr,45` choisit la grenade
et l'angle de la cloche. `--steps auto` ajoute à
`--video` les bruits de pas (ou `--steps SNOW` pour imposer un sol). Sans asset, seul le décor est rendu. `--eye x,y,z`,
`--target x,y,z`, `--fov 40` et `--size 1280x720` imposent la caméra et la taille de l'image.

```bash
planet-studio --capture <dossier_jeu> crown.png --decor Indar:1098,64,300 --eye 150,90,150 --target 0,0,0
flcli carte <dossier_jeu> Indar indar.png     # vue d'ensemble, objets en points
flcli zone <dossier_jeu> Indar Biolab         # acteurs placés et nombre d'instances
flcli terrain <dossier_jeu> Indar 0 0         # chunks .cnk1 autour de (0, 0), contrôle du repère
flcli trous <dossier_jeu> Amerish            # trous du terrain (entrées et puits des bases), par lieu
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
  grenade.rs        lancers de grenades : sortes, geste, vol et rebonds calculés d'un coup
  hits.rs           premier triangle d'un acteur sur le trajet d'une balle ou d'une grenade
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
  app/throw_ui.rs   grenades : menu, inspecteur, trajectoire dans la vue de travail
  app/export_ui.rs  fenêtre Exporter : onglets Vidéo / Image, aperçu, transport, repères d'entrée et de sortie
  app/export_job.rs export vidéo dans un second processus sans fenêtre (`--export-job`) : l'application
                    envoie projet, décor et réglages en une ligne JSON sur stdin, puis `stop` au besoin ;
                    l'avancement revient sur stdout en lignes `@export {json}`. Un second `stop`, ou stdin
                    fermé, abandonne aussi un encodage en 2 passes
  taskbar.rs        avancement de l'export sur l'icône de la barre des tâches de Windows (`ITaskbarList3`)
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
- **Matières des surfaces** : le jeu sait ce que touche une balle grâce à deux endroits. Les objets ont
  chacun une matière, `<MaterialType type="ROCKGREY"/>` dans leur `.adr` (`DEFAULT` ou vide sur beaucoup
  de murs : mêmes impacts que `METAL`) ; leurs fichiers de collision `.cdt` n'en portent aucune. Le
  terrain en a une par mètre carré : la grille de hauteurs PhysX du `.cnk0` donne un numéro par case, le
  dernier bloc de la tuile en fait un écosystème, et le `.zone` donne la matière de l'écosystème
  (`dirtlightbrown`, `snow`…). Vérifié contre les cartes de mélange de cinq continents : là où un
  écosystème domine nettement, au moins 98,9 % des cases concordent. La table des impacts
  (`7DC723168BB962CE`) donne ensuite, pour chaque projectile et chaque matière, la décalcomanie, les
  particules et le son.
- **Pas** : la table des impacts a aussi des lignes `SFX_Footsteps` (course), `_Walk` et `_Land`, avec
  un événement par matière, les mêmes dans les deux versions du jeu. `DEFAULT` y donne le pas sur de la
  terre, alors que pour les balles il donne le trou de métal. Les marques de pas des animations (`Footsteps`, `LeftFoot`) ne servent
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
  pilote le COG ; PELVIS et les os de torsion (`SHOULDERROLL`, `FOREARM`) sont écrits au repos, car
  le calcul le suppose et la tenue d'une arme les tourne (PELVIS de 12 à 27°). L'arme, et les doigts
  que le FBX n'a pas, ne sont pas touchés.
- **Tenue des armes** : les bras viennent des attentes du jeu à la troisième personne
  (`Male_Rifle_IdleActive_PartialUpper`, `Male_Pistol_…`, `Male_Shoulder_…`, `Male_MedPack_…`,
  `Male_RepairTool_…`, `Male_AceTool_…` ; `IdlePassive` pour une arme baissée), sur
  `Male_Base_IdleActive_PartialLower`, sauf celle du lance-roquettes, qui couvre tout le corps. Elles sont enregistrées comme pose des os sans clé. Les armes
  blanches ont la lame sous la poignée : elles sont tournées de 180° dans la main.
- **Squelette Motifect** : il se reconnaît à `LeftShin`, car `LeftLeg` y est la cuisse (le tibia chez
  Mixamo). Ses doigts ont un métacarpien : la première phalange est `Index2`, pas `Index1`. Son
  repos a le bassin à l'origine, les pieds sous le sol : on le remonte pour que l'os le plus bas
  touche le sol, sinon le soldat flotterait à un mètre de haut.
- **Textures de matériau** : le rôle des canaux a été déduit des images (le shader du jeu,
  `Character.efb`, n'est pas dans les archives lues) :
  - `_N` est au format DXT5nm : X dans A, Y dans G (R copie G, B est un masque). La convention est
    celle d'OpenGL (Y vers le haut de l'image), vérifiée par le rotationnel de la carte. Les
    sommets des personnages n'ont pas de normale mais une tangente (+u) et une binormale (−v) ;
    la normale est leur produit, dans le sens donné par le W de la tangente (textures en miroir) ;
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
  - Salles et mobilier (`BumpRigid`, shader `bump` du jeu, désassemblé) : même principe sur UV0,
    mais la cubemap est à l'emplacement `-1856785929` et la dose dans le paramètre `0x5bd277a0`
    (0,6 dans les salles ; `Mesh::bump_detail`). Le relief s'ajoute à la normale (× dose / 2) et la
    rugosité devient √(A² + (R² × dose / 4)²). C'est le grain des dalles.
  - Un relief ou un `_S` est une donnée, pas une couleur, quel que soit son nom : dans près de
    480 cas, un maillage y met une texture au nom ordinaire (`norm.dds`, `glass.dds`, `grey.dds`…), que le
    studio charge en sRGB. Le shader les ramène alors à leurs valeurs brutes (`raw_value`, drapeaux
    y et z de `motion`) ; sinon, le 126 d'un relief plat penchait la normale de 35°. Le `_S` n'est
    corrigé que sur le décor. Le shader `Lava` (veines des rochers corrompus d'Esamir) en est exclu :
    il range autre chose dans ces emplacements, et le studio ne le reproduit pas.
  - Matériaux `TwoSided` (caillebotis, marquages des pistes : 58 modèles) : découpés là où l'alpha de
    la couleur est sous 0,5, sans relief de détail par défaut, avec une texture `Overlay` superposée
    partout sur UV1 (`Mesh::two_sided_overlay`). Sans la découpe, 43 d'entre eux montraient des
    plaques pleines à la place des grilles.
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
    seule couleur or d'alpha 1 : ses nervures sont en métal doré, brillant, sans émissif (décoration d'Auraximas).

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
  Avec un décor, une seconde couche de la carte (tableau de 3) reçoit le décor seul, cadrée sur
  sa zone large ; les personnages gardent leur couche cadrée serrée (ombre nette). Une troisième
  couvre le décor jusqu'à 1 500 m (texels de l'ordre du mètre) et prend le relais, en fondu, au
  bord de la seconde : montagnes et ponts portent leur ombre au loin, et la brume y est coupée. Le
  décor étant fixe, elle n'est redessinée que si le soleil, le décor ou sa zone (calée sur une
  grille de 64 m) change. Le terrain lointain (`.cnk3`) y projette aussi son ombre. Le décor
  multiplie sa couleur par `1 − opacité × (1 − ombre perso) × soleil non masqué par le décor`.
- **Cartes (`.zone`, versions 1 et 2)** : `ZONE`, version, six offsets absolus (écosystèmes, flore, murs
  invisibles, objets, lumières, inconnu), puis la grille du terrain (tuiles de 64 m ; Indar,
  Amerish, Esamir et Hossin font 128 × 128 tuiles, soit 8 192 m de côté). La section objets donne,
  par acteur (`.adr`), sa distance d'affichage puis ses instances de 57 octets : position,
  rotation et échelle (4 × f32 chacune), identifiant (u32), « pas d'ombre » (u8) et
  multiplicateur de LOD (f32). La version 2 (presque toutes les cartes de 2026) n'ajoute qu'un
  octet, avant ce multiplicateur : 58 octets par instance. Il vaut 1 sur quelques bassins et des
  rochers d'Oshur ; son rôle est inconnu et il est ignoré. La rotation est en radians, x = lacet (autour de Y), y = tangage,
  z = roulis, composée comme `D3DXMatrixRotationYawPitchRoll` (Ry · Rx · Rz) ; les bâtiments
  faits de plusieurs pièces s'assemblent bien ainsi. La lecture tombe exactement sur l'offset des
  lumières pour toutes les cartes. Les noms des cartes ne sont dans aucun autre fichier : ils sont
  essayés directement (Indar, Amerish, Esamir, Hossin, VR, Tutorial, quickload ; et dans le jeu de
  2026 Oshur, Nexus, Sanctuary, OutfitWars).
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
- **Décors du Biolab** (`forgelight/src/auraximas.rs`) : le jeu de 2019 date du 13 janvier 2020 et a
  gardé la décoration d'Auraximas, sur toutes les cartes (il existe même un
  `MutatedTrees_01_AURAXIMAS_Lod0.dma`) : neige d'Esamir et nervures en or sur le dôme, neige sur le
  sol, les arbres, les rochers et les bacs. `data/biolab.txt` contient les matériaux des 14 modèles
  dans le jeu actuel, dont les sommets sont les mêmes ; ils remplacent les décorés au chargement.
  Seules les lianes de `MutatedTrees_02` restent cachées : le maillage de 2019 n'a pas leurs
  coordonnées de texture. Un Biolab décoré (`DecorSettings::auraximas`, `--auraximas`) charge ses
  modèles sous un nom en `#auraximas`. Les
  maillages `Invisible` ou `OcclusionModel` (volumes de collision, qui faisaient des plaques
  grises sous les arbres mutants) et `Designer` sans texture ou peints de la couleur de
  remplissage `medium_slate_blue.dds` (occluders des bâtiments de cour
  `Common_Structures_CourtyardBuilding_A_Occluder*`, qui bouchaient les fenêtres d'un panneau
  lavande) ne sont pas dessinés.
- **Ciel (`sky_<carte>.xml`)** : absent de la namelist, retrouvé par son nom. La section `<Dome>`
  liste par heure la texture du dôme (`sky_Indar_Dome_1200.tga`…, 128 × 256, équirectangulaire :
  zénith en haut, horizon au milieu). VR reprend les dômes d'Indar ; Esamir et Hossin ont les leurs.
  Sans fichier (quickload), le ciel d'Indar sert de repli.
  **Hossin** : `sky_hossin.xml` n'est qu'un brouillon en 2019, mais le vrai ciel du jeu de 2026. Quand
  le jeu actuel est ouvert, le studio l'y lit (`RECENT_SKIES`), avec son propre brouillard : il met le
  soleil à moins de 1° de sa place sur cinq captures, de 17,8 h à 20,1 h. Sans lui, Hossin garde le
  ciel sans nom utilisé avant (hash `0x846A5E589613E65F`), plus vert et plus brumeux.
  **Amerish** : de même, le jeu de 2026 affiche son `sky_amerish.xml`, refait depuis 2019. Le studio le
  prend quand le jeu actuel est ouvert, sans décalage d'heure. Ce qui suit ne vaut que sans lui : en
  2019, ce même nom désigne un ancien ciel (dômes d'Indar, brouillard gris-blanc dense, étalonnage
  neutre) qui délavait tout le décor. Le jeu affichait en fait un ciel de `data_x64_0.pack2` au nom inconnu (hash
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
  du soleil diffusé. Une seconde sonde éclaire la scène (diffus et reflets) : la même brume, mais avec
  25 % seulement du soleil diffusé (`HAZE_LIGHT_SUN`), sinon les ombres de l'aube et les salles
  sortent trop claires et trop roses par rapport aux captures ; les cartes qui ne suivent pas
  l'exposition du jeu (plus bas) s'y passent de brume. Les deux sont les couches d'une même texture. Ce shader ne lit ni `Range` ni le voile `<Haze>` de `<Post>` : le studio ne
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
    éclaircit l'image. C'est la règle des cartes qui n'ont pas été comparées au jeu actuel ; pour
    Indar, Esamir et Hossin, voir « Exposition du jeu » plus bas.
  - `<ColorGrading>` : tables `colorkey` par heure (RGB, 256 × 16 : x = tranche de bleu × 16 +
    rouge, y = vert), mêlées entre deux clés. Sur Indar, `colorkey_mildcontrast.tga` de 8 h à
    19 h 30 (courbe en S légère : −0,04 dans les ombres, +0,02 dans les lumières) et
    `colorkey_identity.tga` la nuit ; Amerish, Esamir, Hossin et Nexus ont leurs tables
    d'aube, de midi, de coucher et de nuit. Lues en trilinéaire sur l'image encodée sRGB.
    Une exception, mesurée : sur Esamir, le fichier de 2026 écrit la table de nuit à 22 h, mais huit
    captures du jeu entre 20 h 28 et 21 h 42 la montrent monter plus lentement : environ un tiers par
    heure depuis 20 h au lieu de la moitié, dans les ombres comme dans les clairs. Leur heure est
    calée sur le soleil et la planète dans deux d'entre elles, et suit l'heure d'envoi pour les
    autres. Le studio la fait donc jouer en entier à 23 h (`ESAMIR_NIGHT`) ; suivre le fichier
    donnait des soirs trop bleus. La cause n'est pas connue, et aucune capture ne montre la suite :
    23 h prolonge simplement la montée mesurée.

  Les reflets de l'objectif (`<Lens>`) de cette section ne sont pas lus.
  La force du halo (`<Bloom Strength>`) l'est : 0,05 à 0,15 sur Indar selon l'heure. Avec
  l'étalonnage du jeu et un ciel de carte, le bloom suit alors le jeu (`tonemap` de 2026) : l'image
  entière floutée, sans seuil, mêlée à la nette à cette force, et la nette réduite d'autant là où
  elle est claire. Le shader `bloom` décale aussi le rouge du halo vers le centre et le bleu vers les
  bords. La portée du halo et ce décalage sont calés sur des captures d'Esamir. Le réglage
  « Bloom » multiplie la force (1 = comme le jeu) ; le joueur peut couper cet effet dans le jeu.
  Les lampes peintes du décor (canal B de `_S`) suivent `globalLight` : couleur × 2^(8 B − 4), un
  gain, puis, depuis 2019, un plafond sur le canal le plus fort (`g_emissiveCorrectionScale` et
  `Limit`). La couleur est celle de la surface finie, motifs superposés et crasse compris : un métal
  sale, peint d'une dose moyenne, ne luit presque pas. Avec la couleur de `_C` seule, comme pour les
  LED des personnages, le métal des pistes d'atterrissage sortait presque deux fois trop clair. Le
  programme du jeu fixe le gain et le plafond : 26 à l'aube (`SCENERY_EMISSIVE`, variable avec
  l'heure, voir « Deux facteurs » plus bas) et 24, calés sur des captures.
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
  ambiante du ciel, relativement à un midi d'Indar inchangé (×1,62 : 0,5 IL sous l'`EvComp`, calé
  sur des captures du jeu). Le jeu fond les dômes l'un dans l'autre, alpha compris ; le studio
  aussi.
  **Indar** : le studio assemble deux ciels du jeu. `Sky.xml` (`data_x64_0.pack2`, hash
  `0x2DC4719947363E85`) donne la nébuleuse, la sonde et l'absence de `<Lens>` ;
  `sky_indar_oceans.xml` donne le soleil, l'exposition, le dôme, la brume et les nuages
  (`LIVE_DAY`), avec l'étalonnage des canyons, comme dans le fichier du client de 2026. Comparé
  à des captures du jeu live entre 4,9 h et 9 h, puis à une seule vers 19,75 h ; midi, le coucher et la
  nuit ne l'ont pas été.
  La direction du soleil et des astres va d'une clé à l'autre par l'arc le plus court, à vitesse
  constante : cap et hauteur interpolés séparément mettaient le soleil 5° trop bas à 9 h. Le
  disque du soleil est blanc, et les nuages le cachent, en entier ou en partie, comme sur une vidéo du
  jeu.
  **Exposition du jeu** (`follows_exposure` : Indar, et Amerish, Esamir et Hossin quand leur ciel vient
  du jeu actuel). `WhitePoint`, `EvComp` et la `Brightness` du soleil se lisent comme des indices de pose (en
  IL), pas comme des facteurs : un point blanc plus haut de 1 assombrit l'image de moitié. Trois
  nombres suffisent, les mêmes pour toutes les cartes et toutes les heures :
  - une lumière de luminosité L sort à l'écran à 2^(L + 7,1 − `WhitePoint`) (`SCREEN_EV`) : le dôme, avec
    L = 16 a − 8 + `EvComp`, la lumière ambiante, la nappe haute des nuages (stratus) ;
  - le soleil à 0,55 × 2^(`Brightness` − `WhitePoint`) (`SUN_LIGHT`), sur les surfaces et dans l'air ;
  - la lumière du ciel compte pour 0,3 dans la brume (`FOG_SKY`), sinon celle-ci reste claire à l'ombre
    et les rayons du soleil s'y perdent.

  Cette part de 0,3 vaut aussi quand la brume se reflète dans sa propre sonde (`fog_in_probe`) : à 1,
  la brume blanche et presque opaque d'Hossin la nuit s'éclairait elle-même et sortait deux fois trop
  claire. Et la brume voile le ciel qui éclaire les ombres : sans elle, celles du couchant d'Esamir
  sortaient trois fois trop claires et trop bleues.

  Les trois sont réglés sur 41 captures d'Indar et d'Esamir, pas lus dans le jeu. Ils remplacent une
  dizaine de corrections trouvées à l'œil, par carte et par heure, avec une erreur presque égale sur
  ces captures : c'est la simplicité qui y gagne. La preuve vient d'Hossin, où ces trois nombres n'ont
  pas été réglés : sur 16 captures, de 17,8 h à la nuit, l'écart moyen avec le jeu passe (sur 255) de 25
  à 7 dans la moitié basse de l'image et de 37 à 13 dans la moitié haute, le nouveau ciel compris. Une
  vue d'Indar en fin d'après-midi (19,75 h), hors réglage de ces trois nombres elle aussi, passe de 18 à
  11 et de 44 à 13 ; le couchant d'Esamir (13 captures), de 15 à 13 et de 23 à 12. Restent faux : le sol
  d'Esamir en journée, un peu trop sombre (écart de 9 avant, 10 maintenant).
  Amerish est venu ensuite, sans toucher à ces trois nombres : sur 20 captures, de l'aube à midi,
  l'écart moyen du ciel avec le jeu passe de 45 à 10, le nouveau ciel compris.
  Midi n'est vérifié que sur Esamir et Amerish. Les autres cartes gardent l'ancienne règle tant
  qu'aucune capture récente ne les montre.
  **Nuages à cette exposition** : le shader `Cloud` divise la part de brume du nuage par
  W = 2^(`WhitePoint` − 7,1) une fois de plus que le reste (`cloud_haze_gain`). La nuit, où W descend
  vers 0,12 à 0,16, c'est cette part qui fait le voile clair autour de la lune. La lumière propre du
  nuage suit la loi du soleil, et l'ombre du terrain n'y retire rien. Sa couleur (`Color`) est adoucie
  (puissance 1/2,2, `cloud_tint`). Les nuages couvrent le ciel derrière eux, sauf sur Indar, où ils s'y
  ajoutent (`cloud_cover`). Là où ils le couvrent, la division n'assombrit pas leur brume le jour et le
  soleil ne les éclaire pas au-delà de 1 : à midi sur Esamir, ils sortaient sinon deux fois trop
  contrastés. Ces deux différences sont mesurées sur les captures, pas lues dans les shaders.
  **La sonde** a sa propre exposition : la nuit, les ciels de 2026 d'Amerish et d'Indar donnent au dôme
  un `ProbeEvComp`, que `SkyDome` prend à la place d'`EvComp` pour le ciel qui éclaire la scène, la
  brume et les nuages (`probe_exposure`). Le studio garde celui d'Indar dans la table `LIVE_PROBE_EV`,
  car il lit son ciel dans le jeu de 2019. Deux captures d'Indar la nuit, qui n'ont servi à aucun
  réglage, confirment l'ensemble : la lune est blanche, le ciel et son voile de 5 à 30 % trop clairs.
  L'heure d'une capture se lit à la hauteur du soleil ou au dessin des ombres : à l'aube, huit
  minutes d'erreur changent la lumière de 20 %.
  L'ombre du décor ne retire qu'une part du soleil : 2 × `Opacity` (`<Shadows>` du ciel, shader
  `ShadowProjector` du jeu), soit 60 % à 4 h et 95 % en journée sur Indar. Ces valeurs n'existent
  que dans le jeu de 2026 : la table `LIVE_SHADOWS` les reprend pour Indar, Esamir et Hossin (Amerish
  les lit dans son ciel de 2026) ; les autres cartes gardent une ombre pleine. Comme dans le jeu, un soleil rasant ou la lune éclaire
  donc un peu l'intérieur des bâtiments. L'ombre des personnages n'est pas concernée.
  Avec un ciel de carte, la lumière ne descend pas sous 5° (`MIN_LIGHT_ELEVATION`), alors que le
  disque continue jusqu'à l'horizon : mesuré sur la longueur d'une ombre, dans une seule capture.
  `<Includes>` cite deux fichiers partagés entre cartes (Hossin, Oshur, le tutoriel et la VR
  reprennent les étoiles d'Indar ; Esamir, Koltyr et Nexus ont les leurs, Amerish aussi en 2019 seulement) :
  - `<carte>_starfield.xml`, `<Satellites>` : chaque astre est un carré texturé (case `UVs` d'un
    atlas comme `esamir_planets.dds`) dans la direction `Orientation` (`Yaw` = cap, `Pitch` =
    hauteur, même repère que le soleil), de largeur `Size` en tangente de l'angle (0,075 pour le
    soleil, 0,65 à 0,85 pour la grosse planète), teinté par `Color`. `<Sun/>` marque le soleil ; `Depth` donne l'ordre de dessin. Les
    fonds d'étoiles (`indar_starfield01.dds`, `Size` 3) répètent leur texture 8 fois. Comme le
    shader `Satellite` du jeu, le studio donne aux étoiles, planètes et nébuleuses la couleur brute
    de la texture × `Color` × 2^(m × `Brightness` − 8), où m est la moyenne des trois canaux. La
    luminosité est donc un exposant : le bord éclairé d'une planète brille des dizaines de fois
    plus que sa face sombre, si bien qu'à l'aube et le jour il n'en reste qu'un mince croissant, et
    les étoiles (12 la nuit, 2 à 6 h) s'éteignent. Ces astres s'ajoutent au ciel, atténués par le
    brouillard et par les nuages ; une planète cache les astres plus lointains, jamais le ciel. Le
    soleil et la lune suivent la même loi sur les cartes à l'exposition du jeu : la lune y vaut cent
    fois le blanc à minuit, d'où son disque net dans la brume. L'air et les nuages y atténuent chaque
    astre deux fois, sauf l'air devant le soleil, une seule (`star_or_planet`) : mesuré sur le soleil de
    l'aube, la lune et l'arc de la planète, pas expliqué. Ailleurs, leur disque garde un réglage propre (`Brightness` ramenée à 12) ;
  - `<carte>_Clouds.xml`, `<Clouds>` : `DensityTexture` (`sky_<carte>_clouds.dds`) contient trois
    formes de cumulus (R, G, B) et un voile de stratus (A), mêlés par `TextureDensityWeights`, avec
    `CumulusContrast` (exposant), `CumulusTiling` et `StratusTiling` (répétitions),
    `CumulusScroll` (défilement) et `Color`. Le studio projette la texture sur un plafond plat,
    la lit en bicubique (sinon le contraste fait ressortir la grille de ses pixels, très
    agrandis), et éclaire les nuages par le soleil courant. Leurs seuils suivent la courbe du
    shader `Cloud` (6x⁵ − 15x⁴ + 10x³). Comme dans le jeu de 2026, ils sont posés après le
    brouillard, qui ne les efface donc pas, et en prennent la couleur dans la proportion
    1 000 × min(`Density`, 0,0008) : 80 % sur Indar. `SilverLining` et les réglages
    d'animation interne (`CumulusAnimation*`) ne sont pas repris.
    `ShadowAlpha` règle l'opacité de leur ombre au sol (`g_cloudShadowAlphaPower` du shader
    `globalLight`, dans sa variante `HighQualityLighting`) : 0,6 à 0,7 sur Indar, 0,4 sur Amerish,
    nulle la nuit sur Esamir. Le jeu remonte du point éclairé vers le soleil jusqu'au plafond des
    cumulus (1 000 m), y lit la densité déjà pesée (shader `CloudBlend`), la multiplie par 4 puis
    par `ShadowAlpha`, et n'en retire que la lumière directe du soleil.
    `CloudBlend` a changé entre les deux versions du jeu : en 2019, il additionne R, G et B ; en
    2026, G recouvre B à hauteur de son poids, puis R recouvre le tout (`layer_weights`, dès que le
    dossier du jeu actuel est donné). À 13 h sur Esamir (R 0,9, G 0,5), l'addition rendait les nuages
    et leur ombre trop épais : le relief, presque sans soleil, semblait voilé.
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
  - des indices (u16), des sommets de 12 octets (x, y de 0 à 64 dans le quart, hauteur proche
    et lointaine en 1/32 m, normale) et un lot de rendu par quart.

  Un chunk de niveau n couvre 4 · 2^(n-1) tuiles de 64 m, avec un sommet tous les 2^n m. Le
  repère a été trouvé en essayant toutes les combinaisons (axes, ordre des quarts, sens) et en
  gardant celle où arbustes et rochers tombent sur le sol (`flcli terrain` : écart médian de
  0,9 m sur Indar, 1,25 m sur Hossin, contre 2,7 m et plus pour les autres combinaisons).
  - Dans le nom, `a` suit le z du monde et `b` le x.
  - Le quart 0 est au coin minimal, le 1 vers +z, le 2 vers +x, le 3 vers +x +z.
  - Dans un quart, x et y des sommets suivent x et z du monde.

  Le studio découpe le terrain en cellules de 512 m. Chaque cellule vient entièrement du `.cnk1`
  (dans le rayon) ou du `.cnk3` (au-delà), sans recouvrement. Le `.cnk0` sert à la flore du
  sol (voir plus bas), et de terrain là où une base s'enfonce sous terre.

  **Entrées et puits des bases.** Seul le maillage du `.cnk0` est percé. Sa grille de hauteurs est
  celle de PhysX (`i16` hauteur, puis la matière des deux triangles de la case) : la matière 127 y
  marque les cases sans sol, celles où les triangles manquent (`flcli trous` : une trentaine
  de lieux ou plus sur Indar, Amerish, Esamir et Hossin, et 90 % du Sanctuaire). Le jeu ne montre le `.cnk1`, fermé partout, que de loin :
  dessiné de près, il bouchait portes et puits. Les quarts percés et leurs voisins viennent donc
  du `.cnk0` (un sommet par mètre) ; les autres gardent le `.cnk1`, six fois plus léger.
  - Chaque sommet a deux hauteurs. La première est celle de près, égale à la grille ; la seconde
    est celle du niveau suivant, vers laquelle le jeu fond le sommet avec la distance (écart nul
    entre celle du `.cnk0` et la hauteur proche du `.cnk1`). Le studio fond de l'une à l'autre sur
    les 32 m qui bordent un quart en `.cnk1` : les deux maillages se touchent sans marche.
  - La jupe décrite plus bas ne pend pas autour d'un trou, qu'elle reboucherait.
  - La flore du sol suit le relief dessiné : celui de près dans ces quarts, celui du `.cnk1` ailleurs.

  Pour que les quarts de 128 m ne se voient pas :
  - chaque quart a sa propre texture, lue sans boucler (`ClampToEdge`) : en répétition, le
    filtrage mêlait le bord opposé de la texture et traçait une fine ligne sombre sur chaque bord ;
  - une jupe verticale (12 m sous les quarts proches, 40 m sous les lointains) pend sous les
    arêtes de bord : le terrain proche (un sommet tous les 2 m) et le lointain (8 m) ne tombent
    pas l'un sur l'autre, et le ciel passait par les fissures ;
  - les normales des sommets communs à deux quarts sont moyennées ;
  - le détail des écosystèmes s'estompe près des bords dont le voisin a un autre détail ;
  - il reste entier jusqu'à 36 m de sa limite (240 m en qualité haute), puis laisse la couleur cuite.
    Le shader `Terrain5LayerLod` du jeu ne l'estompe pas avec la distance, et les captures le montrent
    entier jusque vers 220 m, puis absent. L'estomper dès 36 m, comme avant, ne laissait entre 110 et
    200 m que 65 % du contraste fin du jeu (93 % maintenant) ;
  - au loin, le reflet et le lissé du sol sont ceux de `SpecNY` (rouge et vert), comme dans le shader
    `TerrainLodTile` du jeu, au lieu d'une constante.
- **Flore du sol (`<carte>_<a>_<b>.cnk0`)** : même enveloppe que les autres chunks (`CNK0`,
  LZHAM alpha), 4 × 4 tuiles de 64 m. Les plantes y sont déjà placées par le jeu (34,6 millions
  sur Hossin, 55 millions sur Amerish). Contenu décompressé :
  - 16 tuiles : rang x, y (absolus, en tuiles : x suit le z du monde, y le x), deux u32, puis
    leurs écosystèmes (numéro, puis une liste de plantes par couche de flore de l'écosystème),
    un index, une image DDS (mélange des écosystèmes, voir plus bas) et un dernier bloc, la palette :
    un octet par matière PhysX de la tuile, le numéro de son écosystème (voir « Matières des
    surfaces ») ;
  - un maillage fin du terrain : sommets par côté, grille de hauteurs (4 octets par point),
    indices (u16), sommets de 16 octets (x, z de 0 à 64 dans la tuile, hauteur proche et
    lointaine en 1/32 m, normale sur 4 octets, teinte du sol en octets B, V, R, A) et un lot de
    rendu par tuile (jusqu'à 5 120 triangles).
  - Une plante = position compactée (u32) + teinte (octets B, V, R, A, comme une couleur
    Direct3D). Bits 0 à 13 : le triangle de la tuile ; bits 14 à 22 et 23 à 31 : coordonnées
    barycentriques sur 512 (leurs histogrammes décroissent en ligne droite et sont corrélés à
    −0,5 : u + v ≤ 1). `flcli flore` vérifie le repère, avec les hauteurs lointaines, contre
    le `.cnk1` : écart médian 0,00 m sur Hossin (3,3 m à 90 % avec les axes échangés) ; les
    nénuphars, limités à 0 à 4 m d'altitude, y tombent tous sauf 14 sur 1,76 million.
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
    telle quelle et hauteur de mélange ; relief).
    Ces détails se lisent à la position dans la carte, comme dans le jeu, et non à celle du décor,
    dont l'origine est le point choisi : sinon les motifs (blocs de roche nus, fissures enneigées)
    glissent quand on déplace ce point.
  - **Teinte du sol** : couleur = overlay(teinte des sommets, détail mélangé). La teinte est
    dessinée en 128 × 128 points sous la carte de mélange (`quad_tint`), le premier et le dernier
    sur les bords du quart. Le studio la déduisait avant de la texture de couleur cuite : là où
    deux tuiles voisines n'ont pas les mêmes écosystèmes, la déduction virait à l'olive d'un côté,
    avec un bord net.
  - Matériau `FloraModel` : couleur (atlas) multipliée par la teinte de la plante là où le masque
    `_TM` est blanc. La teinte passe au GPU dans la ligne w (inutilisée) de la matrice de
    l'instance. Règles du shader `FloraModelInstanced` : d = distance / 60 m (la hauteur compte
    moitié moins) ; la plante perd jusqu'à la moitié de sa hauteur avec d, le seuil de découpe
    monte de 0,5 à 1 entre d = 0,75 et 1, et sa normale, relief compris et la même des deux côtés,
    est tirée vers la verticale de la plante de b + t (1 − b), b = `BiasNormals` et
    t = `Transmittance`. Ces réglages sont dans le matériau de chaque plante, sous l'empreinte de
    leur nom (`flora_params`) : t vaut 0,71 pour l'herbe d'Indar, 0,85 pour celle d'Esamir, 0,31
    pour un caillou d'Esamir. t sert aussi à l'éclairage, comme le s des feuilles ci-dessous (à
    contre-jour, seulement si `DoubleSided`). `SpecMin`/`Max` et `SpecSmoothnessMin`/`Max` bornent
    reflet et lissé ; `EnableSway` à 0 (cailloux, blocs de neige) coupe le vent. Tangente et
    binormale sont des `Float3` déjà signés, et non des octets : ramenés entre −1 et 1 comme les
    autres, ils donnaient des normales fausses de 130° environ. Les plantes suivent la pente du
    sol (déduit des deux rotations que reçoit chaque instance). Elles ne portent pas d'ombre :
    leur matériau n'a pas de passe `CastShadow`.
  - Matériau `Foliage` (arbres, buissons) : il a une passe `CastShadow`, découpée à 0,5 par
    l'alpha de la couleur (`vs_shadow_leaf`, `fs_shadow_leaf`). Là où un texel de la carte d'ombre
    couvre plusieurs feuilles, il est gardé au hasard selon l'alpha, sinon l'arbre lointain
    perdrait son ombre. Le bleu s de `_S` est la transparence de la feuille (`globalLight` du
    jeu) : au soleil, l'éclairage déborde, sat(N·L + s²) / (1 + s²)² ; à contre-jour s'ajoute
    sat(−N·L) · N·V · s · min(1 / max(R, V, B) − 1, 2). À 254 / 255 et plus, s retombe à 0 : le jeu
    n'en garde que la partie fractionnaire.
    - Teinte (`foliage_params`) : celle du matériau, `OverlayB`, mélangée à la couleur en « overlay »
      sur les valeurs sRGB, là où le rouge du relief le dit (0,5 = neutre). Les fougères d'Hossin
      (0,14 ; 0,17 ; 0,13) renvoient ainsi neuf fois moins de lumière que leur texture. Le shader
      `Foliage` mêle `OverlayB` à `OverlayA` par un bruit, mais les objets d'une carte passent par
      `FoliageInstanced`, qui n'a qu'`OverlayB` ; les captures le confirment sur quatre plantes.
    - Matière : `_S` donne métal (R²), brillance (V²) et rugosité (A), comme pour le reste du décor.
      Une feuille dont la normale fuit l'œil est éclairée comme vue de l'autre côté. Au dos de ses
      triangles, elle tire vers le blanc (`BacksideDesat`), reflète moins (`BacksideSpec`) et sa
      texture est plus floue (`BacksideBlur`), chaque fois en proportion de s.
    - Ombre reçue (`shadow_deep`, shader `ShadowProjector`) : chaque lecture de la carte d'ombre
      avance un peu plus vers le soleil, jusqu'à `LEAF_DEPTH` × s mètres. Les feuilles voisines ne
      font donc pas une ombre pleine, et le soleil entre dans les couronnes. Dans le jeu, cette
      distance dépend de la taille de ses cartes d'ombre, qu'on ne connaît pas : les 100 m du studio
      sont mesurés sur six captures.
    - Une plante ajoutée par l'utilisateur prend la teinte, mais garde une matière mate.
  - Matériau `Trunk` (écorce des arbres d'Indar, plantes du Biolab) : presque le shader `Structure`
    des bâtiments (`structure_params`, genre 5). Une couleur superposée (`Overlay`, texture `_TC`, sur
    le 2e jeu d'UV), dosée par le rouge du relief, réchauffe le bois ; le relief de détail
    (`DetailMask`, `DetailBump`, `DetailFrequency`) l'accompagne. Sans cette règle, les troncs
    d'Indar sortaient gris-violet au lieu de brun-rouge.
- **Anticrénelage** :
  - MSAA : les échantillons sont résolus par le post-traitement, en moyenne pondérée par
    1 / (1 + luminosité). Une moyenne simple en HDR, écrêtée ensuite à 1, gardait un bord
    crénelé partout où un côté dépasse 1 (ciel clair, émissifs, reflet du soleil). Chaque
    échantillon est d'abord borné à 0 : la distorsion des boucliers peut en rendre un négatif, et
    une luminosité de −1 divisait par zéro, ce que le bloom étalait en carré noir. 2× et 8× ne
    sont proposés que si la carte les accepte pour `Rgba16Float` et `Depth32Float` (fonction
    `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` demandée à la création de l'appareil) ;
  - feuillages : `shade` lit l'alpha à la place de chaque échantillon MSAA (`sample_pos`), à un
    niveau de mip d'autant plus net, et ne garde que ceux où il atteint 0,5 (`sample_mask`). La
    découpe est celle d'une image calculée plus grande puis réduite. Avant, un « alpha to coverage »
    donnait les mêmes échantillons à deux feuilles superposées : le ciel perçait entre elles, et les
    couronnes se dégarnissaient. Comme dans le jeu, l'alpha n'est pas renforcé au loin ;
  - bord des plans de feuilles : le centre d'un pixel à cheval sur ce bord est hors du plan, où la
    texture, répétée, rend la feuille du bord opposé (des pointillés dans le ciel autour des
    arbres). La couleur, le relief et `_S` sont donc lus au « centroïde » (`VOut::uvc`) ;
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
  linéaire. Le studio suit les principes des passes `SubsurfaceSwamp` et `Swamp`, désassemblées
  (`swamp_water` dans `render.rs`), sans réglage à l'œil :
  - les algues ne viennent pas d'`Overlay` mais d'un masque : la texture de bruit du moteur
    (`noise.dds`), contrastée par 6x⁵ − 15x⁴ + 10x³, lue à la position dans la carte, à deux
    échelles différentes pour la couleur (taches de quelques dizaines de mètres) et pour la surface
    (mouchetis) ;
  - la couleur est `Tint`, éclairé par le soleil selon la normale du fond et éteint avec la
    profondeur, puis `Overlay` là où il y a des algues : ses couleurs sont aussi sombres que l'eau ;
  - l'eau libre est lisse et à demi métallique (métal 0,5, soit 0,25 après le carré du jeu) ; les
    algues ont une rugosité de 0,55 et le relief d'`OverlayNM`. C'est la différence de reflet, plus
    que la couleur, qui dessine les taches ;
  - les masques d'écriture de ces passes (`ColorWrite` : 7) laissent intact l'alpha du G-buffer. La
    dose de reflet non métallique reste donc celle du **fond** : faible sur la vase, plus forte sur
    une dalle de béton, qui se voit alors sous l'eau. Le studio range cette dose dans l'alpha de
    l'image des normales (`shade_gloss`, d'où son format `Rgba16Float`), copie cette image avant
    l'eau et la relit (`fs_swamp`) ;
  - le jeu mélange la couleur de l'eau à celle du fond dans son G-buffer, donc en valeurs sRGB, puis
    éclaire le tout une seule fois : le fond se voit bien moins qu'avec un mélange de lumières. Le
    studio, qui n'a plus la couleur du fond à ce moment, la retrouve en divisant la lumière qu'il
    renvoie (copie de la scène, brume retirée) par la lumière reçue à la surface ;
  - le reflet du ciel suit la table du jeu (`g_brdfLookupTexture`), approchée par
    (1 − cos)⁵ / (1 + 6 rugosité²) (`game_dose`, écart moyen de 0,025) et sans le plancher de rugosité,
    que le jeu réserve au soleil et aux lampes ;
  - l'eau remplace l'ambiance, la rugosité et la normale du pixel, puis écrit sa profondeur
    (`fs_swamp_depth`) : l'occlusion et les reflets d'écran la voient. Le reflet des bulbes et du
    soleil sur les rides en vient.

  Comparé à sept captures d'Hossin de 2026, du soir à la nuit (aucune en plein midi). Les ronds sont
  procéduraux : une case de 4 m sur deux fait naître un rond toutes les 3,5 à 8,5 s en un point tiré au hasard ; il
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
  sans écrire la profondeur (sauf les marais), et la mélange au décor avec cet alpha, d tiré de la profondeur de
  l'image (comme les champs de force). La couleur de l'eau suit la passe `Subsurface` (mer et
  rivières ; les marais ont la leur, voir plus haut) : en sRGB, 0,65 × `Tint` (gris 0,15 pour les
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
- **Eau des cartes récentes** (`recent_water` dans `water.wgsl`, réglages dans
  `recent_water_params`) : les matériaux `Water2019` et `Water2022` des cartes de 2026 ne suivent
  plus `Water2013`. Le fond passe à travers × teinte^(densité · profondeur / 4), la teinte étant
  `TintSemantic` (sRGB) réglée par l'heure (`MinDayColor`, `MaxDayColor`, `MinNightColor`,
  `MaxNightColor`). La couleur propre de l'eau le couvre de 1 − 2^(−densité · distance) −
  `DepthOpacityBias`. Le reflet prend la moitié du ciel (Schlick 0,02 × `Reflection`), lu avec l'axe
  X retourné : il est inversé d'est en ouest, comme dans le jeu. S'y ajoutent l'éclat du soleil
  (puissance 1536) et son halo (16). Trois reliefs (`BumpMap1` à `3`) défilent chacun à sa vitesse.
  Comparé à des captures d'Esamir (une mare, et le lac dos au
  soleil) ; l'éclat du soleil n'a pas pu l'être. Non repris : le décor reflété à l'écran
  (`g_WaterReflectionTexture`), qu'un essai rendait taché sur les mares. Les rivières
  `StreamWater2019` ont un autre shader et gardent les règles de 2019. Le lac d'Esamir est une
  seule plaque (`Esamir_Props_Water_Massive`) au centre de la carte : une nappe d'eau est donc
  gardée dès que son emprise touche le décor, et non plus seulement son centre (`reaches`).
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
- **Vignettage du jeu** (`g_enableVignette`, shaders `tonemap` et `ToneMapLowEnd`, allumé par
  défaut) : avec l'étalonnage du jeu, la lumière est multipliée avant la courbe par
  1 − 0,75 × min(r², 1), où r² = ((L v)² + (H u)²) / (L² + H²), u et v allant de −1 à 1 et L × H
  étant la taille de l'image. Les axes sont croisés : sur une image large, le haut et le bas
  s'assombrissent bien plus que les côtés. Le réglage « Vignettage » en dose la force
  (1 = comme le jeu). L'exposition du look « Jeu » (+0,8 IL) est calée avec lui.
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
  `fogblur` du jeu, flou radial de sa carte de brouillard et des rayons du soleil, n'est pas
  repris : les rayons du studio se calculent pixel par pixel, sans carte à flouter. À la place,
  `fog_sunlit` fait 48 pas (24 dans le jeu ; 36 si l'image est suréchantillonnée), décalés d'un
  quart de pas entre les quatre pixels d'un bloc de 2 × 2, qui prennent ensuite leur moyenne.
- **Post-traitement** : la scène est dessinée en HDR (`Rgba16Float`), puis :
  - occlusion ambiante à demi-résolution, celle du jeu (shaders `ambientOcclusion` et
    `ambientOcclusionUpsample`, décompilés), à partir de la profondeur (relue dans la cible multiéchantillonnée) et de la
    normale que la scène enregistre, relief des textures compris (reconstruite à partir des voisins
    là où il n'y en a pas) : 24 points de l'écran sur la spirale du jeu (disque de 1/8 de la hauteur
    de l'image, au plus l'équivalent de 20 m), réfléchis selon un motif de 2 × 2 pixels. Ce calcul
    donne une direction cachée et sa part ; `fs_ao_full` les relit en pleine résolution avec la
    normale de chaque pixel, sur quatre voisins qui pèsent moins si leur normale s'écarte de la
    sienne. L'herbe en dépend : sa normale est tirée vers la verticale, donc seul le pied des
    touffes, couvert par les autres brins, s'assombrit. Avec une normale tirée de la profondeur,
    toute la touffe devenait sombre.
    Elle atténue entièrement l'ambiance (ciel, reflets), et en partie la lumière directe (soleil,
    lampes) du décor : le jeu en garde √occlusion, que le studio approche par une part de 0,6
    (`OPAQUE_AO`) ; une plante, sur sa partie translucide, en perd une part (1 − couleur), et la
    lumière qui la traverse reste entière. Chaque passe de la scène écrit donc aussi, dans une
    seconde cible, la lumière que l'occlusion peut retirer, après le brouillard, qu'une surface
    translucide estompe de son alpha ; l'assemblage retire cette lumière × (1 − occlusion). Les
    personnages et les objets ajoutés n'y perdent que l'ambiance. Sa netteté, sa taille et son exposant viennent du ciel de la carte
    (`<Post><AmbientOcclusion>` : 2,667, 0,05 et 3,321 sur Indar) ; les réglages de qualité les
    multiplient ;
  - bloom (hors halo du jeu, voir l'étalonnage) : extraction au-dessus d'un seuil de 1 (avec un genou progressif), 6 réductions
    (filtre « dual Kawase »), remontée en additionnant les niveaux ;
  - profondeur de champ (au choix) ;
  - flou de mouvement (au choix) ;
  - assemblage : couleur − lumière cachée + bloom, étalonnage, vers l'image finale sRGB (l'occlusion
    s'efface sur ce qui dépasse 1 à 2,5 : néons, LED, reflets vifs) ;
  - FXAA puis netteté (au choix).

  Sans effets, l'image est la même qu'avant, à l'anticrénelage près sur quelques bords, désormais
  moyennés en lumière linéaire. La grille et les gizmos sont dessinés avant l'occlusion.
- **Matière du décor** (`scenery_lit`, shaders `globalLight`, `pointLight`, `spotLight` du jeu,
  désassemblés) : la part métallique (R² de `_S`) remplace le diffus par un reflet teinté, le
  vernis (G²) pose dessus un reflet blanc de Beckmann ; les deux sont divisés par |L + V|². Les lampes de la carte et celles des effets du décor suivent la loi du jeu actuel : (1 − d/R)² (R : portée), couleur
  prise sans décodage sRGB × intensité. Les shaders de 2019 avaient une autre loi, portée ×
  (1/d² − 1/R²), que gardent les éclairs des tirs. Une lampe déborde sur les bords d'une feuille et la
  traverse à contre-jour, par la même règle que le soleil. La même force sert aux deux sortes de
  lampes : vérifié la nuit sur les bâtons lumineux d'Hossin (six captures), pas sur les autres objets
  à lampe d'effet (dépôts de munitions, tubes de réapparition, dômes des Biolabs). Le soleil et ces lampes suivent la
  variante de haute qualité du jeu (`LightingQuality` au plus haut) : lobe GGX élargi par le vernis
  pour le métal, masquage de Smith pour le vernis, et un Fresnel de vernis qui retire sa part au
  diffus, même sur une matière sans vernis. Avec la loi simple (l'autre variante de `globalLight`),
  le sol sous un soleil rasant face à la caméra brillait comme un miroir : 241 sur 255 contre 138 dans
  le jeu, et 138 avec celle-ci. L'occlusion ambiante
  les atténue à l'assemblage (voir plus haut). Les zones
  lumineuses : couleur × 2^(8 B − 4), où B est le canal bleu de `_S`, sauf sur le feuillage (matériau
  `Foliage`), qui range cette dose dans le bleu de son relief `_N` (le bleu de son `_S` dit combien la
  feuille laisse passer la lumière). Cinq reliefs sur 26 en ont une : les bulbes et les fleurs
  jaunes d'Hossin, et quelques points d'arbres d'Amerish et des Biolabs. Lue ainsi, sans autre
  réglage, elle donne aux bulbes l'éclat de cinq captures d'Hossin, de 21 h à 1 h 20 ; de jour, rien
  ne la vérifie. Dans le jeu, ils n'éclairent pas ce qui les entoure (`EFX_PlantBulbs` ne joue que des
  particules) : ce sont les bâtons lumineux posés près d'eux, invisibles
  (`Hossin_Props_Lightstick_*`, 2 495 sur la carte), dont la lampe porte à 20 ou 25 m.
  Deux facteurs sont calés sur des captures : 30 pour les lampes (`PLACED_LIGHT` ; 20 avec les
  textures de 2019, aux sols mats) et 26 pour les zones lumineuses (`SCENERY_EMISSIVE`), à l'aube
  d'Indar (point blanc 4,65). Aux autres heures, `sky::lamp_gains` les fait suivre le point blanc,
  qui se comporte comme un indice de pose (en IL) et non comme un diviseur : quand il monte de 1, une
  lampe posée perd la moitié de son éclat à l'écran, une zone lumineuse 40 % (mesuré sur sept heures
  d'Indar et d'Esamir, à 0,33 IL près). Le ciel et le soleil suivent la même loi (« Exposition du jeu », plus haut) ; les
  panneaux `Glow`, les particules et les éclairs des tirs ne la suivent pas encore. Hors des points
  blancs mesurés (4,25 à 8,75), l'éclat ne change plus : midi sur Indar n'est pas vérifié. L'herbe lit `_S` autrement (`floraModel` : R reflet,
  G lissé). Les personnages et les objets ajoutés gardent l'ancienne règle, sauf pour cette lumière propre du feuillage.
- **Cartes du jeu actuel** (`GameData::set_recent`, `--recent DOSSIER` en capture) : si l'utilisateur
  indique le jeu installé, le décor vient de lui en entier : `.zone`, terrain, modèles, textures,
  effets, balises (`read_zone` dans `decor.rs`). Une carte absente ou illisible revient à celle de
  2019 ; `--old-map` (case « Carte de 2019 ») la choisit exprès, elle est gardée dans le projet. Les
  personnages, armes et animations restent ceux de 2019. Un fichier absent de 2019 est cherché dans
  le jeu actuel. Ouvert seul, le jeu actuel est son propre jeu récent (`GameData::recent`) : il se
  reconnaît à ses archives d'Oshur (`is_current_game`). Les boucliers et hologrammes de faction ne sont pas dans les `.zone`.
- **Textures récentes**, sur une carte de 2019 et hors du décor :
  une trentaine de textures de bâtiments et de mobilier (`Common_Structures_*`, `Common_Props_*`)
  sont lues, si l'utilisateur l'indique, dans le jeu installé, refaites depuis 2019 sur le même
  dépliage. Les autres restent celles de 2019, comme leurs modèles. Rien n'est écrit dans ce dossier.
  Le ciel d'Esamir (`takes_recent_sky`) en vient aussi : réglages, dômes, nuages, astres, aurore, et
  la neige soufflée, sans sa nappe de brouillard de 2019. Il suit l'exposition du jeu, comme
  Indar, Hossin et Amerish. L'aurore est à 0,3 de sa force. Comme dans le jeu, l'aurore se voit aussi le jour, derrière les nuages et la brume.
  Les ciels d'Hossin et d'Amerish en viennent de même (`RECENT_SKIES`).
- **Effets lancés au hasard** (`RandomEffect` de `<Carte>Areas.xml`, `fx/gpu.rs`) : autour de la
  caméra, ou près du centre de la zone avec `AreaRelative` (rafales de neige des crêtes d'Esamir).
  `MinFrequency` et `MaxFrequency` sont lus comme des secondes entre deux lancements : par seconde,
  ces rafales feraient un brouillard que les captures du jeu ne montrent pas.
- **Reflets d'écran** (`fs_ssr`, d'après le principe de `SslrCast` et `SslrCompose` du jeu) : à
  demi-résolution, le rayon renvoyé par la surface est suivi dans l'image (48 pas égaux à l'écran,
  puis dichotomie) jusqu'à passer derrière quelque chose. Force : 0,19 × (1 − (rugosité / 0,6)^0,55),
  soit 3 à 4 % sur le sol d'une salle ; fondu sur le dernier cinquième de l'image. Comme dans la
  version de haute qualité du jeu, le rayon suit la normale du décor, relief des textures compris
  (troisième cible de la scène, `NORMAL_FORMAT`), et le flou croît avec la rugosité et avec l'écart
  des normales voisines : le reflet d'un néon se disperse sur le grain du sol. La rugosité voyage dans l'alpha de la cible d'ambiance (1 : pas de reflet, valeur vers
  laquelle toute surface translucide la ramène). Seul le décor en reçoit. Une photo par tuiles
  cherche ses reflets dans l'image entière réduite, comme l'occlusion.
- **Champs de force** (`forcefield.wgsl`) : shaders `ForceFieldColor`, `ForceFieldColor_planar` et
  `AdditiveGlow` du jeu, d'après leur désassemblage, avec les réglages du matériau et de la palette
  de l'acteur (`Mesh::params`). La lumière des éclairs est une radiance, divisée par le point blanc,
  alors que `ForceFieldOpacity` × `ShieldColor` est en unités de l'image. PlanetSideLocal, lui, ne
  fait pas cette division : ses éclairs sont une dizaine de fois plus lumineux. Les champs plans
  (`_planar` : tubes de réapparition, portes) sont pleins de face, et triplés (`PLANAR_FIELD`)
  d'après une capture. Les boucliers lisent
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


## Détails des fonctionnalités

Ce que le [guide](guide.fr.md) ne dit pas : noms de fichiers, méthodes, valeurs et écarts avec le jeu. Ce qui
touche au rendu et aux formats est plus haut, dans [Formats décodés](#formats-décodés).

### Assets et personnages

- **Objets de base** : près de 3 400 de ces acteurs ne sont cités par aucun fichier du client, donc leur nom
  est inconnu. Il est deviné d'après les fichiers qu'ils citent (modèle, palette, textures), puis vérifié par
  le hachage de l'index. Les noms trouvés sont gardés dans `%APPDATA%/PlanetStudio/namelist_acteurs.txt`.
- **Palette** : la palette `.dma` de l'acteur donne les variantes de faction d'un même modèle (écran rouge
  `TREquipmentTerminal.dds` d'un terminal `_TR`, couleur d'un bouclier). Son matériau aussi, quand il garde la
  même disposition des sommets : le maillage de la Lourde VS féminine est partagé, `Character` dans le
  `.dme`, et c'est la palette `…_Auraxium_Lod0.dma` qui en fait une armure Auraxium (`AuraxiumCharacter`).
- **Boucliers ajoutés à la main** (matériaux `ForceField*` : boucliers, portes IFF, dôme de warpgate) : grille
  d'hexagones qui s'efface avec la distance, pas d'ombre portée.
- **Nappe de brouillard** : `Common_Props_Vol_Fog`, qu'aucune carte ne place. Elle s'épaissit là où le sol est
  à plus d'un mètre sous elle, et s'efface au contact du décor.
- **Téléporteurs** : le jeu n'a que des effets de particules (`TeleportTube_*.xml`), sans modèle.
- **Casque intégral** : `<CoveredSlots name="CustomizationHead"/>` dans son `.adr` cache la tête du même
  personnage (par exemple la cagoule de l'infiltré TR).
- **Robots NSO** : ils s'appellent « Common » dans les fichiers. Trois pièces fusionnées : le corps
  `Armor_Common_Male_Skins_Base`, l'armure de classe `Armor_Common_Male_Skins_<classe>_001` et la tête
  `Helmet_Common_Male_All_Look001`.
- **MAX** : l'exosquelette a son propre squelette. Le corps est `Armor_<faction>_Male_Max_Look001` (NSO :
  `Armor_Common_Male_MAX_Base`, le Defector, avec l'armure `Armor_Common_Male_Skins_MAX_001`), coiffé de
  `Helmet_<faction>_Male_Max_Look001` (NSO : `Helmet_Common_Male_All_MAX_001`). Une arme
  `Weapon_<faction>_MaxAntiInfantryLeft001` ou `Right001` est liée aux os `L_WEAPON` et `R_WEAPON`. Une autre
  arme de MAX (`Weapon_*_Max*`) peut être liée au Defector.
- **Listes Armure et Casque** : armures `Look00x`, améliorations `Look001UpgradeNN` (Auraxium, Holographic,
  Gold, variantes de biome), skins `Armor_<faction>_Skins_*` (PS_AVA, Arbiter, Havoc, Operative…), casques de
  classe et casques `All`, et pour les robots les armures SecurityForce et Aurax et les têtes Bot, Operative…
  Les modèles d'interface `*_UI` et les casques NSO féminins (le robot n'a qu'un corps masculin) ne sont pas
  proposés, et les pièces de MAX seulement pour la classe MAX. L'armure se pose sur la tenue de base de la
  classe, qui garde bottes et gants. La troupe de danse garde l'équipement par défaut.
- **Noms du jeu** : ils viennent de `ClientItemDefinitions.txt` et de `Locale/en_us_data.dat`. Une variante
  sans nom propre prend celui de l'armure de base (« … (Lit) ») ; un modèle que le jeu ne nomme pas garde un
  nom tiré du fichier. Le nom du fichier reste dans l'infobulle, et les filtres acceptent les deux.
- **Section Skins de l'inspecteur** : elle apparaît si le corps est une tenue de base
  (`Armor_<faction>_<sexe>_<classe>_Base`, `…_StealthBase`, `Armor_Common_Male_Skins_Base`) ou un corps de MAX.
  Seuls la première armure et le premier casque fusionnés sont remplacés : un soldat assemblé à la main avec
  deux armures garde la seconde.
- **Fusion** (comme le bonemerge de Source) : chaque os du même nom prend la déformation de l'os parent
  (matrice monde × inverse de liaison), et non sa matrice monde. Environ 290 pièces (casquettes `CommissarHat`,
  `Look005Upgrade*`…) viennent d'un squelette aux orientations de liaison différentes : elles sortaient
  tournées de 90° devant le visage.
- **Camouflages par défaut** : Digital (TR), African Forest (NC), Forest Greyscale (VS). Il faut un matériau de
  personnage avec un emplacement de camouflage et une carte de relief. Celui des infiltrateurs TR, VS et NSO ne
  contient que `norm.dds` (un remplissage), et le masque de leur `_N` ne suit pas les pièces de la tenue : le
  motif y tombait en plaques découpées au hasard. L'infiltrateur NC a le sien (AfricanForest).
- **Décalcomanies par défaut** : PowerHouse (TR et NC), logo NS (NSO).

### Pose et animation

- **Pose sur le relief** : si le curseur vise le bord biseauté ou une nervure d'un objet, le personnage va au
  replat le plus proche, à 60 cm au plus. La végétation ne porte pas.
- **Entre deux clés au sol**, la racine suit le relief pas à pas au lieu de la ligne droite, sinon elle
  passerait sous un escalier. Un mur, une rambarde, un meuble ou une pente trop forte l'arrêtent.
- **Pieds sur une pente** : IK des jambes, à l'affichage seulement. Le bassin descend et la jambe du pied le
  plus haut se plie.
- **Marche automatique** : cycles de `ThirdPerson.mrn`, au rythme de la distance parcourue, calculés à
  l'affichage. Les cycles en dents de scie du jeu sont écartés. Le personnage se tourne vers l'arrivée juste
  avant de partir, ou sur place s'il vient d'ailleurs.
- **Arrivée repoussée** : toutes les clés suivantes du personnage sont décalées d'autant, celles des os, des
  pièces attachées et des tirs comprises.
- **Images par seconde** : les clés, les tirs, la plage et les repères sont déplacés avec la cadence. Sans la
  boucle, la lecture s'arrête au point de sortie ; l'enregistrement de caméra garde toute la plage.
- **Mélange** : le mode et la partie du corps viennent du nom du clip (`_Additive`, `_PartialUpper`). Le haut
  du corps commence à SPINELOWER.
- **FBX** : un export *With Skin* marche aussi, le maillage est ignoré. Des deux prises du fichier
  (« Take 001 », vide, et « mixamo.com »), celle qui est animée est gardée. Le déplacement des hanches est mis à
  l'échelle des jambes du soldat. Os reconnus : ceux de Mixamo (`mixamorig:Hips`, `LeftArm`…) et d'Unreal
  (`pelvis`, `spine_01`, `thigh_l`, `upperarm_r`, `index_01_l`…). Si l'avant-bras ou le tibia a un autre nom
  (`upperarm_twist_01_r`, `RightUpLegTwist`), le parent de la main ou du pied est utilisé.
- **Danse du cheval** : calculée par cinématique inverse, pieds et mains placés d'abord. Rebond à chaque temps,
  pas alternés, poings croisés comme sur des rênes, lasso au-dessus de la tête tous les 8 temps.

### Tirs, grenades et sons

- **Effets d'une arme** : le client ne dit pas lesquels elle utilise, ils sont déduits de son nom. La vitesse
  des balles et la dispersion sont des valeurs du studio ; la lumière de la flamme est plus forte que celle du
  jeu, qui ne se verrait pas.
- **Son d'une arme** : aucune table du jeu ne le donne. Il est déduit de sa famille, de sa faction et de sa
  cadence. Une arme automatique joue le son que le jeu a fait pour sa cadence, puis sa fin de rafale. Au loin,
  la version lointaine du son le remplace. L'écho fait partie des sons du jeu, pas du lieu, et un son lointain
  n'arrive pas en retard : il reste calé sur l'image.
- **Son des impacts** : celui que le jeu donne à la matière touchée (métal, terre, roche, neige, glace, bois,
  verre, chair) ; les armes VS ont les leurs. Les roquettes et les grenades explosent avec débris et écho, et
  passent à leur version lointaine entre 175 et 250 m. Pour un fusil à pompe, un plomb sur trois s'entend.
- **Matière au-delà du rayon chargé** : inconnue, c'est alors celle qui domine sur la carte. Un tir garde la
  matière enregistrée avec lui.
- **Grenades** : le geste, les effets, les sons, la mèche et la vitesse maximale de lancer sont ceux du jeu, les
  rebonds des valeurs du studio (neige, sable et herbe rendent moins d'élan). L'effet est déduit du nom du
  modèle. La vue de travail montre un cercle par rebond et une sphère là où elle part.
- **Impacts** : le jeu donne une matière par objet, et une par mètre carré de terrain. Le rendu suit son shader
  `ProjDecal` : projection dans une boîte, couleur et relief de l'atlas `DecalSheet`, fondu aux bords de la
  boîte, avec la distance et en vue rasante. L'image et la rotation sont tirées au hasard, comme en jeu. Aucune
  carte n'en contient : le jeu ne les ajoute qu'au combat.
- **Pas** : lus dans le mouvement des pieds. Course à partir de 2,5 m/s, atterrissage quand les deux pieds se
  posent ensemble ; sur place, une course peut donc sonner comme une marche. Les MAX ont des pas par faction.
- **Objets sans matière** : le jeu n'en donne pas à certains (conteneurs, passerelles des murs modulaires). En
  suivant sa table, une balle y fait un trou de métal, mais un pas y sonne comme de la terre.

### Caméras et export

- **Caméra prédéfinie** : les clés sont assez serrées pour que la spline reste sur le cercle et suive la courbe
  de vitesse. L'aperçu n'écrit rien : les exports utilisent toujours la vraie caméra, et piloter celle-ci à la
  main le met en pause jusqu'au prochain réglage (sauf une caméra embarquée, qui se règle dans l'aperçu).
- **Courbes de vitesse** : un fichier `.pscurve` chacune, dans `Documents/PlanetStudio/curves`. Une courbe
  importée du même nom qu'une autre prend un numéro, sans la remplacer.
- **Photos par tuiles** : l'image entière est d'abord rendue en petit. L'occlusion y lit ce qui est hors de la
  tuile, sinon le bord d'une tuile s'éclaircirait près d'un personnage.
- **Ambiance « Jeu (live) »** : rendu des tons et vignettage du jeu, table d'étalonnage selon l'heure (`<Post>`
  du ciel), et +0,8 IL, calés sur des captures d'Indar du serveur live (désert, canyons, savane au coucher).
  Contraste, saturation et teinte restent neutres. Le sable du désert n'y est pas écrêté, alors que le studio
  neutre le brûle.
- **Objectif** : un grain par pixel de l'image exportée, nouveau à chaque image. Le flou d'arrière-plan est un %
  de la hauteur de l'image.
- **Encodeurs** : en Rust, sans ffmpeg, H.264 par OpenH264 (compilé depuis ses sources, profil High), AV1 par
  rav1e, et multiplexage MP4 écrit à la main. ffmpeg peut servir à la place, avec les encodeurs de la carte
  graphique, si l'utilisateur choisit de le télécharger ; il n'est jamais installé sans le dire. HEVC passe
  toujours par lui (NVENC, AMF, Quick Sync ou x265).
- **VBR en 2 passes** : les images attendent dans un fichier temporaire à côté de la vidéo, supprimé à la fin.
  La première passe mesure la complexité de chaque seconde, la seconde répartit le débit. Un export arrêté y
  passe quand même, sauf « Abandonner ». Fermer PlanetStudio l'abandonne aussi.
- **Cadences** : 10, 12, 15, 23,976, 24, 25, 29,97, 30, 50, 59,94, 60, 119,88 et 120 images par seconde. L'animation
  est rééchantillonnée.
- **Son** : piste AAC stéréo à 192 kbit/s, encodée par Windows, ou par ffmpeg quand il encode la vidéo. Sans
  l'encodeur de Windows (éditions « N »), le son va dans un `.wav` à côté. Si rien ne s'entend dans la plage, la
  vidéo n'a pas de piste son.

### Rendu et lumière

- **Cartes des textures** : couleur `_C`, relief `_N` (coutures, plaques, rivets) et `_S` (métal, brillance,
  occlusion des reflets). Le canal B de `_S` donne les zones lumineuses, avec la couleur de `_C` seule, sans
  camouflage ni détail répété. Une LED peinte sombre et saturée (turquoise VS, rouge TR, jaune NC) est ramenée
  vers sa pleine intensité, puis portée au-delà du seuil du bloom (×4). L'occlusion n'assombrit pas ces lumières.
  Sur le décor, l'éclat suit la règle du jeu et garde la couleur peinte.
- **En capture** : `--no-relief` et `--no-emissive` coupent le relief et les lumières, `--emissive 1.5` règle leur
  intensité.
- **Auraxium** : armures `Look001Upgrade02_Auraxium`, armes `Weapon_*_Auraxium` et garnitures de véhicules
  `*_Attachment_LitTrim*_Auraxium` (Prowler, Sunderer, Galaxy, quad…).
- **Qualité graphique** : ombres en 1024 (bords nets), 2048 ou 4096, et 4096 à bords plus doux en ultra ; détail du
  sol visible de 60 à 350 m ; particules de ×0,5 à ×1,5. Là où un texel couvre plusieurs pixels, le filtrage
  bicubique est un Catmull-Rom. Dans une image suréchantillonnée, des textures plus fines sont lues, jusqu'à un
  niveau de mip. En flore basse, la découpe des feuillages est celle d'origine, nette.
- **Préréglages** : « Aperçu » a la vue à 75 %, les ombres moyennes, les textures 1/2, le terrain et les
  particules moyens, sans occlusion ni reflets d'écran (le « SSLR » du jeu). « Rendu final » a les ombres et le
  terrain ultra.
- **Soleil animé** : l'azimut tourne par le plus court chemin. Après la dernière clé supprimée, le soleil reste là
  où elle le mettait.
- **Panoramas d'Indar** : il n'y a pas de `indar_ambient_c.dds`. Ils s'appellent `indar_canyons_c.dds` (celui que
  cite la `<Probe>` de `sky_Indar.xml`) et `indar_highlands_c.dds` (hauts plateaux, arbres de la savane).
  L'intensité agit aussi en mode Studio, sur le dôme et la lumière de remplissage.

### Décor

- **Rayon et horizon** : de 30 m à 6 km. Le terrain a un point tous les 2 m et 25 cm par pixel de texture dans le
  rayon, un point tous les 8 m au-delà, jusqu'à 2,5 km ou au rayon + 1 km. Sans terrain, la hauteur du sol est
  estimée d'après les objets posés près du lieu.
- **Détail du sol** : jusqu'à environ 240 m (réglable), mélange du shader `Terrain5LayerLod` : couleur, relief et
  reflet de chaque écosystème, bornés par les réglages du `.zone`. Il est projeté sur le plan auquel la pente fait
  le plus face (dessus ou côté), avec un fondu seulement près des arêtes. Entre deux écosystèmes, la hauteur de
  mélange fait dépasser les cailloux et les touffes avant les creux. La teinte du jeu (une couleur par sommet) est
  retrouvée à 2 m près ; au-delà du détail, le reflet est une moyenne. Sans `.cnk0`, il n'y a qu'un détail de sol
  et un de roche par quart de 128 m, fondus sur 16 m avec les voisins.
- **Flore du sol** : posée jusqu'à 60 m de la vue de travail et de la caméra de prise, et reposée quand l'une
  d'elles s'éloigne de 20 m.
- **Dessin** : par instances, une matrice par objet et un appel de dessin par modèle. Ombres floues jusqu'à 1,5 km
  au-delà de la zone précise. Les niveaux de détail des objets ne sont pas lus : toujours le modèle de base.
- **Eau** (`Water2013`) : opaque à 25 m de fond, elle s'efface sur les derniers centimètres au bord. Marais
  (`SwampWater`) : algues de `Hossin_Props_Water_Algae_OC.dds`, écume de `water_foam_algae_C.dds`. Les rivières des
  cartes récentes gardent l'ancien rendu.
- **Ciel** : le disque du soleil reste là où sont les ombres, même si le soleil est réglé à la main ou animé. Si le
  soleil est animé, changer l'heure pose une clé. L'auréole du soleil bas vient de `<Lens><Haze SunStr>` (Amerish,
  Esamir, Nexus). La lumière ambiante du ciel compte le dôme, le relief lointain du continent et la brume ; les
  projets enregistrés avant ce réglage gardent leur ambiance.
- **Brume** : plus dense près du sol, elle prend la couleur du ciel dans la direction du regard et la lumière du
  soleil qu'elle diffuse. Au loin, le décor s'y fond avant le bord du terrain chargé. Les rayons du soleil sont le
  réglage « Fog Shadows » du jeu ; sans brouillard, l'air seul fait les faisceaux.
- **Ambiance d'Indar personnelle** : les réglages faits dans PlanetSideLocal. Elle et « Comme le jeu » règlent aussi
  l'exposition et la température du post-traitement.
- **Lampes** : les 128 plus proches parmi celles qui éclairent le champ, sans ombre (portée médiane de 10 m). Celles
  en limite entrent et sortent en fondu. Avec le ciel de la carte, leur force suit l'heure.
- **Vent** : le poids de chaque sommet vient de sa couleur (nul au pied, jusqu'à 0,4 dans les couronnes), ou de la
  hauteur pour l'herbe. Le rythme vient de `<Wind><Sway>`, dans le ciel de la carte : des rafales tous les 90 m à
  14 m/s sur Indar, Amerish et Hossin, plus larges et plus rapides sur Esamir. Le mouvement est un bruit 3D qui
  défile, comme dans les shaders du jeu. Les ombres suivent.
- **Balises rouges** des antennes et des tours (`Lights_CommunicationEquip_*_red.xml`, `Lights_OutpostTower_red.xml`) :
  allumées une demi-seconde toutes les secondes et demie, elles grossissent avec la distance pour rester visibles
  jusqu'à 800 m. Quand les effets du décor sont affichés, les feux d'origine les remplacent.
- **Effets du décor** : lus dans les `.fxd` et les `.xml` du jeu. 256 copies de chaque effet au plus, les plus
  proches de la caméra. Ceux que le jeu lance au hasard autour du joueur (sable, neige, feuilles) ont la même
  densité, mais leurs positions ne dépendent que du temps et de la caméra, pour que deux exports soient identiques.
  Leurs projecteurs n'ont pas d'ombre, et l'effet des Auraximas n'est pas joué. Cochés pour un nouveau décor, ils
  restent décochés dans les projets plus anciens.
- **Matériaux lumineux** : écrans holographiques (`BumpRigidHologram*`), ampoules (`SimpleEmissive`) et grille des
  bacs du Biolab (`GlowBlend*`) ajoutent leur lumière, et le noir y est transparent. Les panneaux `Glow` des portails
  et des arbres corrompus d'Esamir sont opaques et sombres. Tous suivent l'intensité des zones émissives.
- **Boucliers du décor** : dômes `ForceField`, portes `ForceField_planar` teintées à la couleur de la faction, et
  `AdditiveGlow` pour le stand de tir de la VR et les antennes d'Esamir.
- **Particules d'ambiance** : textures du jeu (`leaves_strip_02.dds`, `Sand.dds`, `leaves_desert.dds`,
  `snow_strip.dds`, `smoke_mist.dds`, `Bugs_Butterflies_strip.dds`). Leurs couches sont décrites dans
  `particles.rs`, avec les ordres de grandeur des `.xml` du jeu (`Leaves_green_HossinTreeBig_30m_loop`,
  `Sand_GroundCover`, `Leaves_Desert_Blowing`, `Snow_Blowing_01`, `Nexus_Snow_Standard_01`, `Bugs_Butterflies_01`),
  sans les lire. Elles reçoivent les ombres du décor et la brume.
- `flcli audit` liste, carte par carte, les effets et les matériaux du décor, et ce qui ne peut pas s'afficher.

### Fichiers et réglages

- **Projet** : un `.psproj` (JSON) dans `Documents/PlanetStudio`. Sans nom, l'enregistrement automatique écrit
  `sans_titre_N.psproj`.
- **Configuration** : le dossier du jeu, la langue, les touches, la caméra de vol et la qualité graphique sont dans
  `%APPDATA%/PlanetStudio/config.json`.
- **Index des noms** : environ 158 000 noms pour 170 000 fichiers, établi une fois et gardé dans les
  `namelist*.txt` de `%APPDATA%/PlanetStudio`.
- **Touches de déplacement** : lues par leur position sur le clavier (`Z` `Q` `S` `D` en AZERTY sont `W` `A` `S` `D`
  en QWERTY). Une touche déjà prise est retirée de l'autre action.
- **Mise à jour** : l'archive est téléchargée, son empreinte SHA-256 vérifiée, et l'exécutable remplacé au
  redémarrage. Une version compilée depuis les sources ne se met jamais à jour seule.

### Ce qui manque encore

- `Helmet_NC_Male_All_Look013` est cité, mais son maillage (`_LOD0.dme`) n'est pas dans les archives. Le
  lance-roquettes Auraxium (`Weapon_Common_RocketLauncher001_Auraxium`, matériau `Model_RigidSkinned_2Overlay` avec
  une table `Auraxium_4.dds`) garde l'aspect d'un modèle ordinaire.
- Le relief de détail répété des personnages (`Shared_Characters_*`, choisi par `_DS`).
- Le panorama d'ambiance en fond : il ne fait que 256×128 pixels, trop flou pour un arrière-plan. La grille garde sa
  couleur la nuit, et l'ombre au sol suppose un sol plat à y = 0.
- L'échelle, la position et la rotation d'une décalcomanie.
- Les sons des véhicules, de l'ambiance, des roquettes en vol et des servomoteurs des MAX.
- Les véhicules faits de plusieurs `.adr` (châssis, tourelle…) ne s'assemblent pas tout seuls.

## Publier une version

Publier une version : mettre la version de `Cargo.toml` à jour, renommer le titre « Unreleased » de
`CHANGELOG.md` et « Non publié » de `CHANGELOG.fr.md` avec cette version (`## 0.2.0`), puis pousser un
tag (`git tag v0.2.0`, `git push origin v0.2.0`). Le workflow `.github/workflows/release.yml` compile,
publie l'archive et son empreinte. La partie de `CHANGELOG.md` sur cette version, avec ses
`### Features` et `### Bug fixes`, devient le texte de la Release, suivie de la partie en français dans
un bloc repliable. La fenêtre de mise à jour affiche celle de sa langue, ou l'anglais s'il n'y a pas de
traduction. Sans partie dans `CHANGELOG.md`, le workflow liste les titres des commits.

## Site web

Le [site](https://wowiloveschwepps.github.io/PlanetStudio/fr/) est dans `site/` : une page d'accueil par
langue (`index.html` et `fr/index.html`, avec les mêmes parties), un `site.css` et un `site.js` communs. Le
reste vient de `docs/`, et `site/build.py` assemble le tout :

- les captures sont celles du README, dans `docs/img` ;
- le guide est fait à partir de `docs/first-scene.fr.md`, puis de `docs/guide.fr.md`, une page par ligne de
  son sommaire (et de leurs versions anglaises) ;
- l'aide est faite à partir de `docs/help.fr.md` (et de `docs/help.md`), sur une seule page. Chaque question a son ancre,
  pour donner un lien direct vers une réponse, par exemple `/fr/aide/#avertissement` ;
- les nouveautés sont faites à partir de `CHANGELOG.fr.md` (et de `CHANGELOG.md`) : une partie par version
  (`/fr/nouveautes/#0.13.0`), ses lignes rangées par sujet, le mot placé avant le premier deux-points. « Non publié »
  reste caché, car le site est en ligne avant l'appli. La date d'une version est celle du commit qui a écrit son titre ;
- le menu et le bas de page de ces pages sont ceux de l'accueil.

Le workflow `.github/workflows/pages.yml` publie le site quand `site/`, `docs/` ou un journal change
sur `main`, avec tout l'historique du dépôt pour les dates. Il échoue si un lien est cassé, si une partie du guide manque à son sommaire, ou si les deux langues n'ont pas
les mêmes parties. Le bouton de téléchargement donne toujours la dernière Release : il dépend du nom
`PlanetStudio-windows-x64.zip`.

Pour le voir sur ton PC, lance ces commandes, puis ouvre <http://localhost:8000> :

```bash
pip install markdown-it-py==4.2.0 pillow==12.3.0
python site/build.py
python -m http.server 8000 -d target/site
```
