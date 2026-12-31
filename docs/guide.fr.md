# PlanetStudio : guide détaillé

*[English version](guide.md)* · [Retour au README](../README.fr.md) · [Documentation technique](technical.fr.md)

Chaque fonctionnalité en profondeur : réglages, comportement et fidélité au jeu. Pour une visite
rapide en images, commence par le [README](../README.fr.md).

## Sommaire

- Assets et personnages : [Navigateur d'assets](#navigateur-dassets) · [Objets de base](#objets-de-base) · [Créer un soldat](#creer-un-soldat) · [Armes et outils en main](#armes-en-main) · [Liens entre acteurs](#liens-entre-acteurs) · [Camouflages](#camouflages) · [Décalcomanies](#decalcomanies)
- Pose et animation : [Pose](#pose) · [Déplacer un personnage à la souris](#deplacer-un-personnage) · [Copier-coller de pose](#copier-coller-de-pose) · [Grille au sol orientable](#grille-au-sol) · [Sol et marche automatique](#sol-et-marche) · [Timeline à images clés](#timeline) · [Animations du jeu](#animations-du-jeu) · [Mélange d'animations](#melange-danimations) · [Animations FBX (Mixamo)](#animations-fbx) · [Danses de groupe](#danses-de-groupe)
- Combat et son : [Tirs](#tirs) · [Grenades](#grenades) · [Impacts](#impacts) · [Bruits de pas](#bruits-de-pas)
- Caméras et image : [Deux caméras](#deux-cameras) · [Caméra prédéfinie](#camera-predefinie) · [Photo](#photo) · [Post-traitement](#post-traitement) · [Fenêtre Exporter](#fenetre-exporter)
- Rendu et lumière : [Matériaux du jeu](#materiaux-du-jeu) · [Qualité graphique](#qualite-graphique) · [Soleil](#soleil) · [Ombres](#ombres) · [Ambiances](#ambiances)
- Cartes et projets : [Décor des cartes](#decor-des-cartes) · [Annuler / rétablir](#annuler-retablir)
- Réglages : [Premier lancement et mises à jour](#premier-lancement) · [Raccourcis et caméra de vol](#raccourcis)
- [Limites actuelles et pistes](#limites)

<a id="navigateur-dassets"></a>

## Navigateur d'assets

**Navigateur d'assets** : environ 7 600 acteurs (`.adr`) et 12 700 modèles (`.dme`), avec recherche et
catégories (personnages, armes, véhicules, objets de base, décor).

<a id="objets-de-base"></a>

## Objets de base

**Objets de base** (catégorie du navigateur, avec un filtre TR / NC / VS / neutres) : environ
570 terminaux (équipement, véhicules, avions, warpgate), boucliers et portes IFF, tubes de
réapparition, générateurs, points de capture, tubes de gravité… Le jeu ne les place pas dans
les cartes : c'est le serveur qui les fait apparaître, et le décor chargé d'une carte ne les
contient donc pas. On les ajoute à la main, comme un personnage.
- Près de 3 400 de ces acteurs ne sont cités par aucun fichier du client, et leur nom est donc
  inconnu. On le devine à partir des fichiers qu'ils citent (modèle, palette, textures), puis
  on le vérifie par le hash de l'index. Les noms trouvés sont gardés dans
  `%APPDATA%/PlanetStudio/namelist_acteurs.txt`.
- La **palette** `.dma` de l'acteur est appliquée : elle donne les variantes de faction d'un
  même modèle (écran rouge `TREquipmentTerminal.dds` d'un terminal `_TR`, couleur d'un
  bouclier). Son matériau aussi, quand il garde la même disposition des sommets : le maillage
  de la Lourde VS femme est partagé, `Character` dans le `.dme`, et c'est la palette
  `…_Auraxium_Lod0.dma` qui en fait une armure Auraxium (`AuraxiumCharacter`).
- Les **champs de force** (matériaux `ForceField*` : boucliers, portes IFF, dôme de la
  warpgate) sont translucides et lumineux, à la couleur de faction de leur palette (TR rouge,
  NC bleu, VS violet), avec un réseau d'hexagones qui s'efface de loin. Ils ne projettent pas
  d'ombre.
- **Brouillard au sol** : le jeu a une nappe de brouillard, `Common_Props_Vol_Fog` (cherchez
  « vol fog »), qu'aucune carte ne place. Ajoutez-la comme un acteur, puis déplacez-la et
  agrandissez-la : un disque de 112 m dont la brume qui dérive s'épaissit là où le sol est à
  plus d'un mètre sous elle, et s'adoucit au contact du décor. Enfoncez-la dans le terrain pour
  qu'elle remplisse un creux ou une vallée.
- Les téléporteurs du jeu ne sont qu'un effet de particules (`TeleportTube_*.xml`), sans
  modèle : ils ne sont pas disponibles.

![Boucliers TR, NC et VS](boucliers_factions.png)

<a id="creer-un-soldat"></a>

## Créer un soldat

**Créer un soldat** : choisissez la faction (TR, NC, VS ou NSO), le sexe, la classe et le visage. Le
logiciel assemble l'armure, la tête et le casque, et fusionne leurs squelettes.
Comme dans le jeu, un casque intégral (`<CoveredSlots name="CustomizationHead"/>` dans son
`.adr`, ex. la cagoule de l'infiltré TR) masque la tête du même personnage ; la tête réapparaît
si on masque ou retire le casque.
Les robots NSO s'appellent « Common » dans les fichiers du jeu. Un robot se compose de trois
éléments fusionnés : le corps `Armor_Common_Male_Skins_Base`, l'armure de classe
`Armor_Common_Male_Skins_<classe>_001` et la tête-caméra `Helmet_Common_Male_All_Look001`. La
recherche « nso » ou « robot » les retrouve.
- **MAX** (classe « MAX », hommes seulement, sans visage) : l'exosquelette a son propre
  squelette. Le corps est `Armor_<faction>_Male_Max_Look001` (robot NSO :
  `Armor_Common_Male_MAX_Base`, le Defector, avec l'armure `Armor_Common_Male_Skins_MAX_001` ;
  la recherche « defector » le retrouve), coiffé de
  `Helmet_<faction>_Male_Max_Look001` (NSO : `Helmet_Common_Male_All_MAX_001`). Une arme
  anti-infanterie est liée à chaque bras, sur les os `L_WEAPON` et `R_WEAPON`
  (`Weapon_<faction>_MaxAntiInfantryLeft001` / `Right001`) ; le Defector NSO garde ses mains,
  sans arme. On peut changer d'arme ou en lier une au Defector (autre arme
  MAX `Weapon_*_Max*`) avec un lien « os ». Les listes Armure et Casque proposent les
  améliorations `Look001UpgradeNN` (Auraxium, Holographic…), les skins Havoc, Sigma, Darkstar…
  et les casques MAX.
- **Skins** (listes Armure et Casque du panneau) : toutes les pièces d'armure et tous les
  casques du jeu pour la faction, le sexe et la classe choisis, soit environ 1 960 modèles en
  tout (armures `Look00x`, `Upgrade`, Auraxium, Holographic, Gold, variantes de biome, skins
  `Armor_<faction>_Skins_*` comme PS_AVA, Arbiter, Havoc ou Operative ; casques de classe et
  casques `All`, casquettes, éditions spéciales ; pour les robots NSO, armures SecurityForce et
  Aurax et têtes Bot, Operative…). Chaque liste a un filtre (plusieurs mots possibles :
  « drakon lit ») et le bouton 🎲 tire armure et casque au hasard ; ↺ revient au
  soldat par défaut. Une pièce d'armure se pose par-dessus la combinaison de base de la
  classe, qui garde bottes et gants. La classe « Base » propose les armures de toutes les
  classes. Les pièces de MAX n'apparaissent que pour la classe MAX ; les modèles d'interface
  `*_UI` et les casques NSO féminins (le robot n'a qu'un corps masculin) ne sont pas proposés. La troupe de danseurs garde l'équipement par
  défaut.
- **Noms du jeu** : armures et casques portent leur nom officiel en anglais (« Heavy Assault
  Drakon Armor », « Commissar Cap »), lu dans ton installation (`ClientItemDefinitions.txt` et
  `Locale/en_us_data.dat`). Une variante sans nom propre reprend celui de l'armure de base
  (« … (Lit) ») ; les modèles que le jeu ne nomme pas gardent un nom tiré du fichier. Le nom du
  fichier reste visible dans l'infobulle et dans la liste des assets, et les filtres acceptent
  les deux.
- **Changer les skins d'un soldat existant** (inspecteur, section Skins) : sélectionnez le
  corps ou l'une de ses pièces. Les mêmes listes Armure et Casque, plus « Aucune » / « Aucun
  casque » et 🎲, remplacent la pièce fusionnée sur le corps. La nouvelle pièce reprend le
  camouflage et la décalcomanie du corps, et le remplacement s'annule en un seul Ctrl+Z.
  La section apparaît pour tout acteur dont le corps est une tenue de base de soldat
  (`Armor_<faction>_<sexe>_<classe>_Base`, `…_StealthBase`, robot `Armor_Common_Male_Skins_Base`)
  ou un corps de MAX (`Armor_<faction>_Male_Max_Look001`, `Armor_Common_Male_MAX_Base`).

<a id="armes-en-main"></a>

## Armes et outils en main

**Armes et outils en main** : clic droit sur un personnage dans la vue (ou dans la liste Scène, puis
**🔫 Arme ou outil…**), et choisissez ce qu'il tient. Ses bras prennent la tenue du jeu pour cet objet.
- **La liste** range les armes et outils du jeu par genre, sous leur nom officiel : fusils, pistolets,
  lance-roquettes, couteaux, grenades, mines, outils de médecin, d'ingénieur et d'infiltré… Elle s'en
  tient à la faction du personnage et aux armes communes, sauf si « Toutes les factions » est coché.
  La recherche accepte plusieurs mots, et le survol d'un nom montre l'objet.
- **En joue / Arme baissée** passe d'une tenue à l'autre pour une arme à feu. Les couteaux, les
  grenades et la plupart des outils n'en ont qu'une.
- **Changer d'arme** : la nouvelle prend la place de l'ancienne, avec son camouflage et sa
  décalcomanie. Les tirs déjà posés sur la timeline passent à la nouvelle si le logiciel sait la
  faire tirer (pas les lance-flammes ni les armes-jouets), et sont retirés sinon. **✖** vide la main.
  Chacun de ces changements s'annule en un seul Ctrl+Z.
- **Un MAX** a une liste par bras, gauche et droit.
- La tenue est la pose des os sans clé : elle reste sous la marche automatique, et un os que vous avez
  posé ou animé garde ses clés.

<a id="liens-entre-acteurs"></a>

## Liens entre acteurs

**Liens entre acteurs** :
- *Fusion d'os* (comme le bonemerge de Source) : tête, casque ou pièces d'armure suivent le squelette
  de l'acteur parent.
  Chaque os de même nom reprend la déformation de celui du parent (matrice monde × liaison
  inverse), pas sa matrice monde : environ 290 pièces (casquettes `CommissarHat`,
  `Look005Upgrade*`…) viennent d'un squelette aux orientations de liaison différentes, et
  sortaient tournées de 90° devant le visage.
- *Attache à un os* : par exemple une arme sur `R_WEAPON` (pour qu'elle soit bien tenue, voir
  [Armes et outils en main](#armes-en-main)).

<a id="camouflages"></a>

## Camouflages

**Camouflages** (inspecteur de l'acteur, section Camouflage) : aucun (couleurs d'origine), le
camouflage par défaut de l'armure (TR : Digital, NC : African Forest, VS : Forest Greyscale) ou
l'un des quelque 160 motifs du jeu, avec un filtre de recherche. L'échelle du motif et son
intensité se règlent. Le choix s'applique aussi aux acteurs fusionnés (tête, casque) et peut
être étendu à tous les personnages ; il est enregistré dans le projet. Bottes, gants, ceinture,
genouillères et emblèmes gardent leurs couleurs, comme dans le jeu. Les combinaisons
d'infiltrateur TR, VS et NSO ne prennent pas de camouflage : leur emplacement ne contient que
`norm.dds` (texture de remplissage), et le masque de leur `_N` ne suit pas les pièces de la
tenue (le motif y tombait en taches découpées au hasard). Celle du NC a le sien (AfricanForest).

<a id="decalcomanies"></a>

## Décalcomanies

**Décalcomanies** (inspecteur de l'acteur, section Décalcomanie) : aucune, celle de l'armure
(TR et NC : PowerHouse, NSO : logo NS) ou l'une des quelque 200 décalcomanies du jeu
(`Decal_*`), avec filtre et opacité. Elle se pose sur les épaulières, comme dans le jeu, par-dessus
le camouflage. Même propagation et même enregistrement que le camouflage.

<a id="pose"></a>

## Pose

**Pose** : un gizmo de rotation (anneaux par axe local, plus un anneau de rotation libre) et un gizmo
de translation. L'inspecteur permet aussi de taper les angles. On sélectionne un os en cliquant sur une
articulation ou dans l'arbre des os.

<a id="deplacer-un-personnage"></a>

## Déplacer un personnage à la souris

**Déplacer un personnage à la souris** : clic gauche tenu sur son corps, puis glisser. Il glisse
sur le sol en restant sous le curseur, même si un os était sélectionné (`Ctrl` : aimanté aux
carreaux de la grille, dans son orientation). Un clic simple sélectionne toujours une articulation.
Un clic droit sur le sol de la vue propose **➕ Ajouter un soldat ici**.

<a id="copier-coller-de-pose"></a>

## Copier-coller de pose

**Copier-coller de pose** : `Ctrl+C` copie la pose du personnage sélectionné, `Ctrl+V` la colle sur
un autre personnage à l'image courante (`Ctrl+Maj+V` : en miroir gauche / droite). Les mêmes
commandes sont dans le menu Édition, dans l'inspecteur et au clic droit sur un personnage de la
liste Scène. « Coller l'animation » recopie toutes les clés des os, pas seulement l'image
courante. « Coller la position » place le personnage à l'endroit et dans l'orientation de celui
qui a été copié (sans toucher à sa pose ni à son échelle). Entre un homme, une femme ou un robot, la pose garde les longueurs d'os du personnage
qui la reçoit.

<a id="grille-au-sol"></a>

## Grille au sol orientable

**Grille au sol orientable** : Affichage > Grille > Rotation (glisser, taper un angle, pas de
15°), ou « Aligner sur le personnage sélectionné ». « Placer sous le personnage sélectionné »
(touche G) pose la grille à ses pieds, sur un toit ou un étage ; à l'inverse, « Poser le
personnage au centre de la grille » amène ses pieds au centre de la grille (clé à l'image
courante, sans changer son orientation) ; « Hauteur » l'ajuste et
« Origine » la ramène en (0, 0, 0). Angle et position sont enregistrés avec le projet.

<a id="sol-et-marche"></a>

## Sol et marche automatique

**Sol et marche automatique** (fenêtre « 🗺 Choisir une carte et un
lieu… ») :
- **Personnages posés sur le sol** : un personnage glissé à la souris se pose sur le relief du
  décor : le terrain, et aussi les sols, escaliers et toits des bâtiments, les passerelles et
  les rochers (pas la végétation). Il reste où il est sur une pente plus forte que le maximum
  (35° par défaut, réglable de 5° à 80°). Viser l'arête biseautée ou une nervure d'un objet le pose sur l'appui plat le plus proche, à 60 cm au plus.
- Une marche avec déplacement suit le sol et monte les marches une à une ; un mur, une rambarde
  ou un meuble l'arrête, comme une pente trop forte. Entre deux clés de position posées au sol,
  la racine suit le sol pas à pas au lieu de la ligne droite (elle ne passe plus sous un
  escalier).
- **Pieds sur les pentes** (cinématique inverse des jambes, à l'affichage) : chaque pied se pose
  sur le sol sous lui, le bassin descend et la jambe du pied le plus haut se plie.
- En allant de A à B, le personnage se tourne vers B (juste avant de partir, ou sur place en A
  s'il arrivait d'ailleurs).
- **Marche automatique** : quand un personnage va d'une position (clé) à une autre éloignée d'au
  moins 30 cm, il regarde où il va et marche, ou court s'il va vite (plus de 3 m/s), avec les
  cycles du jeu (`ThirdPerson.mrn`), au rythme du chemin parcouru : ses pieds ne glissent pas.
  C'est calculé à l'affichage, sans écrire de clés : déplacer l'arrivée change la marche. Une
  animation déjà posée sur ses os entre les deux positions garde la main. L'allure (l'arme ou
  l'outil tenu en marchant) se choisit : fusil, pistolet, lance-roquettes, lance-grenades,
  trousse de soins ou outil de construction. Les cycles en dents de scie du jeu sont écartés.
- **Tracé des déplacements** (menu Affichage) : la vue de travail montre la ligne que suit
  chaque personnage au sol de A à B, avec des chevrons dans le sens de la marche, un petit
  cercle au départ et un double cercle à l'arrivée. Il monte les marches comme le personnage,
  s'estompe là où il est déjà passé et suit B pendant qu'on le glisse. Il n'apparaît jamais dans
  la prise, les photos ni les vidéos.
- **Durée du trajet** : une étiquette en B donne la distance, la durée et la vitesse moyenne.
  Au-delà du sprint du jeu (6,5 m/s), le tracé passe au rouge et l'étiquette propose la durée
  qu'il faudrait, avec des boutons pour arriver en marchant (2 m/s), en courant (4 m/s) ou en
  sprint : la clé d'arrivée est repoussée, et les clés suivantes du personnage (os, pièces
  attachées et tirs compris) d'autant. « Limiter la vitesse des personnages » (désactivé par défaut) le
  fait tout seul quand on lâche un personnage trop loin.

<a id="timeline"></a>

## Timeline à images clés

**Timeline à images clés** : chaque modification pose une clé à l'image courante. Trois
interpolations sont proposées (lissée, linéaire, palier) pour les nouvelles clés ; « Vitesse », dans
les outils 🎥 Prise, passe toutes les clés de caméra déjà posées en vitesse douce ou linéaire. Un clic sur un losange place la tête de
lecture exactement sur sa clé (la clé la plus proche de la souris est prise, et le curseur change
au survol) ; les clés se déplacent par glisser et se suppriment par clic droit, sur les quatre
pistes (acteurs, caméra de prise, soleil, ambiance), avec Ctrl+Z pour annuler. On peut aussi
poser une clé sur toute la pose, lire en boucle et changer le nombre d'images par seconde : les clés, les tirs,
la plage et les repères suivent, donc la durée et la vitesse ne changent pas (une valeur plus basse
peut fondre des clés très proches, Ctrl+Z les rend). La vidéo a sa propre cadence dans la fenêtre
d'export : avec 30 ips ici, elle peut sortir en 60 ips, tout aussi fluide. Avec
une entrée et une sortie posées, la lecture boucle entre les deux (ou s'arrête sur la sortie
sans la boucle) ; l'enregistrement de la caméra garde la plage complète.

<a id="animations-du-jeu"></a>

## Animations du jeu

**Animations du jeu** (onglet « 🏃 Animations du jeu ») : environ 1 300 clips de `ThirdPerson.mrn`
(courses, tir, recharges, morts, véhicules, emotes…), avec recherche et filtre par catégorie.
Un clic prévisualise le clip en boucle sur le personnage sélectionné. Le bouton « Écrire dans la
timeline » le convertit en clés, avec un réglage de vitesse et de répétitions. On peut aussi ne
garder qu'une seule pose. Les clés obtenues se retouchent ensuite à la main.
Avec « Déplacement », la trajectoire du clip est appliquée à la position de l'acteur :
une course avance réellement (environ 4 m/s), un virage tourne, et les répétitions
s'enchaînent bout à bout.

<a id="melange-danimations"></a>

## Mélange d'animations

**Mélange d'animations** (section « Mélange » de l'onglet Animations) :
- *Remplacer* : le clip remplace l'animation existante, selon un poids réglable de 0 à 1 et avec
  des fondus d'entrée et de sortie exprimés en images ;
- *Superposer* : le clip s'ajoute par-dessus l'animation déjà présente. C'est le mode des clips
  « Additive » du jeu (recul, visée) ;
- *Partie du corps* : tout le corps, le haut (de SPINELOWER vers le haut) ou le bas. On peut par
  exemple garder les jambes d'une course et mettre une tenue de fusil sur le haut du corps.

Le mode et la partie du corps sont choisis automatiquement d'après le nom du clip
(`_Additive`, `_PartialUpper`).

<a id="animations-fbx"></a>

## Animations FBX (Mixamo)

**Animations FBX (Mixamo)** (onglet Animations, section « 🎞 Animations FBX ») : on importe une
animation de [Mixamo](https://www.mixamo.com) et elle est transférée sur le squelette du soldat.
À l'export Mixamo, choisissez le format *FBX Binary* et *Without Skin* (la cadence 30 ou 60 i/s
n'a pas d'importance). Un export *With Skin* marche aussi : le maillage est ignoré, et des deux
prises du fichier (« Take 001 », vide, et « mixamo.com ») on garde celle qui est animée.
- Pour importer : glissez le `.fbx` sur la fenêtre, cliquez sur un fichier proposé (ceux de
  Téléchargements et de `Documents/PlanetStudio`), ou collez son chemin puis « Importer ».
- Le clip importé se comporte comme ceux du jeu : aperçu en boucle, vitesse, répétitions, poids,
  fondus, partie du corps, puis « Écrire dans la timeline ».
- Le déplacement du bassin (Hips) est conservé, mis à l'échelle de la longueur des jambes du
  soldat. Pour une marche ou une course sur place, cochez *In Place* sur Mixamo.
- Les noms d'os Mixamo (`mixamorig:Hips`, `LeftArm`…) et Unreal (`pelvis`, `spine_01`, `thigh_l`,
  `upperarm_r`, `index_01_l`…, fréquents sur Sketchfab) sont reconnus. Si l'avant-bras ou le
  tibia porte un autre nom (`upperarm_twist_01_r`, `RightUpLegTwist`), on prend le parent de la
  main ou du pied. Les FBX texte (ASCII) ne sont pas lus.
- Les packs [Motifect](https://motifect.io) sont reconnus aussi : importez les fichiers du dossier
  `Animations` (FBX), pas ceux du dossier `BVH`. Leurs marches et leurs courses avancent
  vraiment, il n'y a pas de version sur place.

![Danse Mixamo transférée sur un soldat TR](anim_fbx_mixamo.png)

<a id="danses-de-groupe"></a>

## Danses de groupe

**Danses de groupe** (en haut de l'onglet Animations) : on choisit la danse dans la liste
« Danse », soit la danse du cheval, soit l'une des animations FBX importées.
- La « danse du cheval » est calculée par cinématique inverse. On place les pieds et les mains,
  et le squelette suit. Elle contient le rebond sur chaque temps, des appuis alternés, des poings
  croisés comme sur des rênes, et le lasso au-dessus de la tête tous les 8 temps. Le tempo et la
  durée sont réglables. Elle fonctionne sur tous les personnages, robots NSO compris.
- Une danse FBX est transférée sur le squelette de chaque personnage (homme ou femme), et peut être
  répétée plusieurs fois à la suite.
- « Faire danser » : le personnage sélectionné. « Faire danser tous les personnages » : toute la
  scène danse en même temps.
- « Créer une troupe » : de 2 à 24 soldats aux factions mélangées (TR, NC, VS, NSO), avec classes,
  sexes et visages variés, placés en formation en V et qui dansent dès leur chargement.

<a id="tirs"></a>

## Tirs

**Tirs** : un soldat armé tire avec « 🔫 Tirer » dans l'inspecteur (droit devant le
canon), ou vers un point par un clic droit dans la vue : « 🔫 Tirer ici », ou « 🔫 Se tourner et
tirer ici » pour lui faire face d'abord. Une seule clé sur la piste « 🔫 Tirs » de la timeline donne
tout le reste, toujours identique à une image donnée : flash et sa lumière, fumée, douilles,
traçantes, recul, et l'impact sur ce qui est touché (décor, sol ou autre personnage).
- La clé se glisse, se clique pour retrouver ses réglages et se supprime d'un clic droit. Réglages :
  image, nombre de coups, cadence, dispersion, vitesse, recul, matière touchée, traçante. Tout
  s'annule, s'enregistre avec le projet et se retrouve dans les photos et les vidéos.
- La matière touchée est lue dans le décor, comme pour les [impacts](#impacts) (cela vaut pour les
  nouveaux tirs : les anciens gardent la matière enregistrée avec eux).
- Les effets, la cadence et l'animation de recul sont ceux du jeu. Le recul s'ajoute à n'importe
  quelle pose, et la main gauche reste sur l'arme. Si plusieurs rafales d'un même soldat se
  chevauchent, seule la dernière partie fait bouger le corps.
- Les trous de balles dans le décor suivent la timeline : ils ne s'ajoutent pas aux impacts posés
  à la main.
- **Son** : les tirs s'entendent pendant la lecture et dans les vidéos, avec les sons du jeu,
  depuis la caméra affichée (la caméra de prise dans un export) : plus faibles avec la distance,
  remplacés au loin par leur version lointaine, à gauche ou à droite selon la direction. Une arme
  automatique joue le son que le jeu a fait pour sa cadence, puis sa fin de rafale. Le bouton
  « 🔊 » à côté de « Boucle » règle le volume de la lecture ou la coupe, sans effet sur les exports.
- **Son des impacts** : chaque balle s'entend à son arrivée, au point touché, avec le bruit que le
  jeu donne à sa matière (métal, terre, roche, neige, glace, bois, verre, chair) ; les armes VS ont
  les leurs. Les roquettes et les grenades explosent, avec débris et écho, et passent à
  leur version lointaine entre 175 et 250 m. Pour un fusil à pompe, un plomb sur trois s'entend.

<a id="grenades"></a>

## Grenades

**Grenades** : sélectionnez un soldat, puis clic droit là où la grenade doit tomber : « 💣 Lancer une
grenade ici », ou « 💣 Se tourner et lancer ici » pour lui faire face d'abord. « 💣 Lancer », dans
l'inspecteur, la jette droit devant. Une seule clé, sur la même piste que les tirs, donne tout le
reste, toujours identique à une image donnée : le geste, le vol en cloche, les rebonds, l'explosion,
la brûlure au sol et les bruits.
- **Le geste** est celui du jeu. Il se joue par-dessus n'importe quelle pose, même en marchant : la main
  droite prend la grenade à la ceinture et la lâche une demi-seconde après la clé, pendant que la
  gauche garde l'arme. Décochez « Geste du lancer » pour animer le bras vous-même : la grenade part
  alors de la main à l'image de la clé.
- **La grenade** : à fragmentation de sa faction, sauf si vous en choisissez une autre dans la liste
  (fumigène, soin, réparation, résurrection, IEM, flash, commotion, antivéhicule, incendiaire,
  collante, couteaux de lancer…). Si le soldat en a déjà une [en main](#armes-en-main), c'est elle qui part, et elle
  y revient pour le lancer suivant.
- **Le vol** tombe sur le point cliqué, puis rebondit sur le sol, les murs, les caisses, les véhicules et
  les autres personnages. Un véhicule qui roule emporte la grenade arrêtée sur lui. La vue de travail le montre en pointillés, avec un cercle par rebond et une sphère là où
  la grenade part. « Cloche » règle la hauteur de l'arc, « Rebond » l'élan rendu par un sol dur (la
  neige, le sable et l'herbe en rendent moins).
- **« Part »** choisit ce qui la déclenche : la fin de la mèche, le premier choc ou l'arrêt au sol. Chaque
  grenade arrive avec le réglage et la mèche du jeu ; un nuage ou un champ de soin a aussi sa durée.
  La timeline s'allonge au besoin, pour que l'effet se voie en entier.
- Tout s'annule, s'enregistre avec le projet et se retrouve dans les photos et les vidéos. Un MAX n'a
  pas de main libre : il ne lance rien.

<a id="impacts"></a>

## Impacts

**Impacts** : le même clic droit, sur n'importe quelle surface du décor (sol,
mur, toit, rocher), pose un impact du jeu : impacts de balles selon la matière (béton, métal,
bois, verre, terre…), brûlures d'explosion et de grenade, entailles de couteau, traces de chenilles
des véhicules (alignées sur la direction du clic), neige soufflée.

Le menu dit d'abord de quoi est faite la surface (« Surface : Métal »), puis propose les trous de
balles et les entailles que le jeu laisse sur cette matière, un bouton par taille. La matière est
celle dont se sert le jeu : une par objet, et une par mètre carré de terrain. Pour lui, la plupart des
murs sont en métal, même s'ils ressemblent à du béton ; survole le nom pour voir l'objet et ce que le
jeu en dit. Dessous, les 70 impacts restent disponibles quelle que soit la surface, rangés par famille
avec leur taille. « Encore » repose le dernier : s'il allait avec sa surface, il s'adapte à la nouvelle
(un trou dans le métal devient un trou dans la roche). « ✖ Retirer cet impact » enlève celui qui est
sous le curseur, et le menu Décor les compte et les retire tous d'un coup.

Chaque impact
reçoit une vignette et une rotation au hasard, comme dans le jeu, reste collé au décor, s'annule
(Ctrl+Z) et s'enregistre avec le projet. Le rendu reprend le shader `ProjDecal` du jeu :
projection dans une boîte, couleur et relief de la planche `DecalSheet`, effacement en bord de
boîte, avec la distance et sous un angle rasant (le jeu ne les pose qu'en combat : aucune carte
n'en contient).

<a id="bruits-de-pas"></a>

## Bruits de pas

**Bruits de pas** : dès qu'un soldat pose le pied, on entend le pas du jeu,
dans la vue et dans les vidéos. Les pas sont lus sur le mouvement des pieds : ils marchent avec les
animations du jeu, la marche automatique, les imports Mixamo, les danses et les poses faites à la main.
- L'allure choisit le bruit : marche, course (à partir de 2,5 m/s) ou atterrissage quand les deux
  pieds se posent ensemble. Un MAX a ses propres pas, selon son empire.
- Ce qui est sous le pied aussi, comme dans le jeu : l'objet (métal, grille métallique, roche,
  bois…), le mètre carré de terrain (terre, herbe, roche, neige…) ou l'eau peu profonde ; du métal
  sans décor. Le menu « 🔊 » permet d'imposer un même sol partout, de régler le volume des pas et de
  les couper.
- Le volume des pas (200 % par défaut) vaut aussi pour les exports : à 100 %, celui du jeu, une
  marche s'entend à peine.

<a id="deux-cameras"></a>

## Deux caméras

**Deux caméras**, comme dans Source Filmmaker :
- la *caméra de travail* 🛠 : libre, pour poser et régler la scène, jamais rendue ;
- la *caméra de prise* 🎥 : celle qui fait la photo et la vidéo. Elle existe toujours (fixe) et
  devient animée dès qu'on lui pose une clé.

On bascule de l'une à l'autre avec C ou les boutons en haut de la vue. En vue « Prise », l'orbite,
la molette, le déplacement et F pilotent la caméra de prise ; si elle est animée, chaque mouvement
pose une clé à l'image courante. Le cadre affiché correspond exactement à l'image exportée
(le hors-champ est assombri). En vue de travail, la caméra de prise est dessinée (pyramide cyan)
et un moniteur en haut à droite montre ce qu'elle filme ; un clic dessus y fait passer.
« 📷 Placer la prise ici » met la caméra de prise à la place de la vue de travail.

<a id="camera-predefinie"></a>

## Caméra prédéfinie

**Caméra prédéfinie** (bouton « 🎞 Caméra prédéfinie » en haut de la vue) : une fenêtre en
trois étapes pour créer un mouvement de caméra tout prêt autour d'un personnage.
1. *Personnage filmé* : le personnage sélectionné (ou le seul de la scène ; une tête, un casque
   ou une arme renvoient au corps qui les porte).
2. *Mouvement* : tour à 360°, demi-tour 180°, arc 90°, spirale montante, travelling avant /
   arrière, grue, plan fixe (la caméra se place sans bouger), ou caméra embarquée (POV) : voir
   plus bas.
3. *Réglages* (enregistrés) : cadrage (gros plan visage, gros plan pieds, plan taille, en pied,
   large), champ de
   vision (celui de la caméra de prise, ou réglé pour le plan), distance (automatique : celle
   qui donne le cadrage avec ce champ de vision ; ou réglée en mètres), hauteur
   (contre-plongée, à hauteur, plongée, vue du dessus), côté ou côté de départ (dans la liste, ou
   en degrés juste à côté : 0° de face, 90° à la gauche du personnage, 180° de dos, -90° à sa
   droite ; au-delà de 180°, l'angle continue de l'autre côté), sens, durée, vitesse
   (douce, constante, par élans, ou dessinée à la souris : voir plus bas), suivi du
   personnage s'il bouge, effacement des anciennes clés de caméra (sinon le mouvement est
   inséré à l'image de début, avec une coupe franche avant et après), image de début (celle de
   la tête de lecture à l'ouverture, modifiable).

**Caméra embarquée (POV)** : la caméra est fixée sur le personnage et suit tous ses mouvements.
*Emplacement* : yeux, casque, épaule droite, épaule gauche ou torse. *Champ de vision*, *Orientation*
et *Décalage* (en centimètres, depuis l'emplacement) placent l'image ; en vue Prise, un clic droit
tenu oriente la caméra et les touches de vol la décalent. *Stabilisation* adoucit les secousses de la
tête, sans jamais décrocher la caméra du personnage. *Inclinaison* dit combien l'image penche avec la
tête : à 0 %, l'horizon reste droit. Décochez « Pour toute la vidéo » pour ne l'utiliser que pendant
un moment : la caméra coupe vers le personnage à l'image de début, puis revient au plan d'avant.
Rien n'est figé : si vous changez l'animation ou le trajet du personnage ensuite, la caméra suit. Sur
la timeline, une barre verte montre où la caméra est embarquée. En vue Prise, K y pose une nouvelle
clé, même si le personnage qui la porte est sélectionné : la caméra passe en douceur d'un réglage à
l'autre. Rouvrir la fenêtre sur une caméra embarquée reprend ses réglages, pour changer son
emplacement ou sa stabilisation. En vue Prise, un clic traverse le personnage qui la
porte et prend celui qui est derrière.

**Courbe de vitesse** : le graphique sous « Vitesse » montre la vitesse de la caméra (en hauteur) au
fil du temps (de gauche à droite), avec la tête de lecture en rouge. Glissez un point pour le
déplacer, cliquez à côté pour en ajouter un, clic droit pour l'enlever ; la vitesse devient alors
« perso ». Seule la forme compte : la durée et le trajet ne changent pas, la caméra va plus vite là
où la courbe est haute, plus lentement là où elle est basse, et s'arrête là où elle touche le bas.
À vitesse constante, un tour à 360° boucle sans à-coup ; une courbe qui commence et finit à la même
hauteur, au-dessus de zéro, aussi.

**Garder et partager une courbe** : « 💾 Mes courbes » enregistre celle du graphique sous un nom et
liste celles déjà enregistrées. « 📤 Partager » montre son fichier `.pscurve` dans l'Explorateur, prêt
à envoyer ; l'autre personne l'ouvre avec « 📥 Importer… », ou en le glissant sur la fenêtre de
PlanetStudio. Les courbes sont dans `Documents/PlanetStudio/curves`, un fichier par courbe ; une
courbe importée qui porte le nom d'une autre prend un numéro, sans la remplacer.

**Aperçu en direct** : tant que la fenêtre est ouverte, la caméra de prise (vue Prise, moniteur
et pyramide de visée de la vue de travail) montre le plan calculé avec les réglages du moment ;
changer un réglage passe en vue Prise. « ▶ Lire l'aperçu » le joue depuis son début. Rien
n'est écrit avant OK : Annuler ou fermer la fenêtre rend la caméra d'avant, et les exports
utilisent toujours la vraie caméra (un message le dit si vous enregistrez, exportez ou prenez une
photo pendant un aperçu). Piloter ou modifier la caméra de prise à la main met l'aperçu en pause
jusqu'au prochain changement de réglage ; une caméra embarquée, elle, s'oriente directement dans
l'aperçu, et Ctrl+Z annule le geste.

Un résumé dit ce qui va se passer ; **OK** écrit sur la caméra de prise exactement la piste de
l'aperçu (des clés assez serrées pour que la spline reste sur le cercle et suive la courbe de
vitesse) et passe en vue
Prise : Espace pour voir le mouvement. Les clés restent modifiables ; Ctrl+Z annule.
« 🗑 Effacer toutes les clés de caméra », en bas de la fenêtre, rend la caméra de prise fixe.

<a id="photo"></a>

## Photo

**Photo** (P, ou Fichier > Prendre une photo) : l'image courante vue par la caméra de prise, avec
les réglages de l'onglet Image de la fenêtre Exporter (format, nom, taille), jusqu'à
15360×8640. Les grandes images sont rendues par tuiles : une
4K suréchantillonnée 3× ou 4×, ou une 8K, ne dépasse plus la mémoire de la carte graphique.
L'image entière est d'abord rendue en réduit : l'occlusion ambiante y retrouve ce qui est hors
de la tuile, sans quoi chaque bord de tuile s'éclaircirait d'un coup près d'un personnage.

<a id="post-traitement"></a>

## Post-traitement

**Post-traitement** (Affichage > 🎨 Post-traitement…, enregistré dans le projet ; la vue, les
photos et les vidéos l'utilisent) :
- étalonnage : exposition, rendu des tons (écrêtage d'origine, filmique doux qui n'adoucit que
  les hautes lumières, ACES contrasté, AgX), contraste, saturation, température et teinte ;
- **étalonnage du jeu selon l'heure** : avec le ciel d'une carte, le rendu des tons et la
  table d'étalonnage du jeu à l'heure du ciel (plein jour, coucher, nuit) remplacent le rendu
  des tons choisi (voir `<Post>` dans « Ciel » plus bas) ;
- objectif : vignettage, grain de pellicule (un grain par pixel de l'image exportée, qui change
  à chaque image d'une vidéo), saleté de l'objectif, reflets du soleil et netteté ;
- profondeur de champ : mise au point sur la cible de la caméra (elle suit la caméra animée)
  ou à une distance donnée, et flou de l'arrière-plan en % de la hauteur de l'image (même
  rendu quelle que soit la taille d'export) ;
- flou de mouvement, d'après le shader du jeu : le décor se brouille selon le mouvement de la
  caméra, les personnages et véhicules selon le leur (un sujet que la caméra suit reste net). À
  1, la durée d'une image du jeu à 60 images/s. Vue « Prise », photos et vidéos ; dans la vue
  de travail, seuls les acteurs animés ;
- trois ambiances toutes prêtes : **Neutre** (l'image telle que rendue), **Cinéma** et
  **Jeu (live)**. Cette dernière prend le rendu des tons, l'étalonnage du jeu selon l'heure et
  son vignettage, plus +0,8 IL, calés sur des captures d'Indar du serveur live
  (désert, canyons, savane au coucher). Le contraste, la saturation et la teinte restent neutres. Le jeu n'écrête pas le
  sable du désert (le studio neutre le brûle). Elle va avec le ciel, le brouillard
  et la lumière ambiante de la carte.

  ![Indar : studio avant, studio « Jeu (live) » (version 0.4, avec l'ancien Reinhard), jeu](comparaison_indar_live.jpg)

<a id="fenetre-exporter"></a>

## Fenêtre Exporter

**Fenêtre Exporter** (bouton 🎬 Exporter de la vue, ou Fichier > Exporter), dans l'esprit
d'Adobe Media Encoder : réglages à gauche, aperçu de la caméra de prise à droite (post-traitement
compris), barre de temps et transport (début, image précédente, lecture / pause, image suivante,
fin), résumé du fichier et bouton d'export en bas. Les réglages sont gardés d'une session à l'autre.
- **Format de prise de vue** : la caméra de prise a son propre format (largeur × hauteur,
  enregistré dans le projet, 1920 × 1080 par défaut), réglé par le bouton `▭ 1920×1080` de la
  barre 🎥 Prise ou par la section « Caméra de prise » de la fenêtre Exporter : 720p, 1080p,
  1440p, 4K, ultra-large 21:9, cinéma 2,39:1, vertical 9:16, carré, portrait 4:5, photo 3:2, A4,
  ou personnalisé (proportions verrouillables). Il fixe le cadre de la vue « Prise » et les
  proportions de toutes les images ; vidéos et photos en sont un multiple (×0,5 à ×4, ou une
  largeur libre) : par exemple vidéo ×1 en 1080p et photo ×2 en 4K, avec le même cadrage.
- **Onglet Vidéo** — formats : H.264 (MP4, jusqu'en 4K), HEVC / H.265 (MP4, jusqu'en 8K,
  avec ffmpeg), AV1 (MP4, jusqu'en 8K), GIF animé,
  séquence d'images (PNG, JPEG, TIFF, WebP, BMP, TGA) ; taille : multiple du format de prise
  (×0,5, ×1, ×1,5, ×2, ×3, ×4) ou largeur libre ; images/s : celle
  du projet ou 10, 12, 15, 23,976, 24, 25, 29,97, 30, 50, 59,94, 60, 119,88, 120 (l'animation est
  rééchantillonnée, sa durée ne change pas) ; débit : CBR, VBR 1 passe, VBR 2 passes, CRF, avec
  débit cible et débit maximal (H.264, HEVC) ; plage : timeline entière, entrée / sortie (repères posés
  sous l'aperçu, glissables, enregistrés dans le projet et visibles sur la timeline) ou
  personnalisée. Si un fichier du même nom existe, une fenêtre propose d'ajouter un numéro, de
  changer de nom ou de l'écraser.
- **Onglet Image** : l'image courante, en PNG, JPEG (qualité réglable), TIFF, WebP, BMP ou TGA ;
  nom du fichier, numérotation automatique pour ne pas écraser, taille en multiple du format de
  prise (×2 par défaut), post-traitement et qualité du rendu dans la fenêtre.
- **Travailler pendant un export** : une vidéo s'exporte en arrière-plan, dans un second PlanetStudio
  sans fenêtre. Il garde le projet, le décor et les réglages tels qu'ils étaient au clic sur
  Exporter : tu peux continuer à modifier, ou ouvrir un autre projet, sans changer la vidéo. La barre
  d'état affiche l'avancement ; un clic dessus ouvre la fenêtre, où l'export peut être arrêté. L'icône
  de l'application, dans la barre des tâches de Windows, l'affiche aussi, même fenêtre réduite ; une fois
  les exports finis, elle passe au rouge si l'un d'eux a échoué, jusqu'à ton retour dans PlanetStudio. La vue
  est moins fluide pendant ce temps, et l'export demande de la mémoire graphique pour une seconde
  copie de la scène. Fermer PlanetStudio pendant un export demande confirmation. Un export
  arrêté garde les images déjà rendues ; en VBR 2 passes, elles passent encore par les deux passes, sauf si
  tu cliques sur « Abandonner » (la vidéo n'est alors pas écrite, comme à la fermeture de PlanetStudio).
- **File d'attente** : le bouton « File d'attente » met une vidéo de côté, « Exporter à la suite » la lance dès
  que celle en cours est finie. La file peut mélanger projets et cartes ; les exports passent un par
  un. Elle n'est pas gardée quand PlanetStudio se ferme.
- **Son** des tirs et des pas (section Options, coché par défaut) : piste AAC stéréo à 192 kbit/s dans les MP4,
  encodée par Windows (ou par ffmpeg s'il encode la vidéo) ; fichier `.wav` à côté d'une séquence
  d'images. Un GIF n'a pas de son, et une plage sans rien à entendre donne une vidéo sans piste son. Si
  l'encodeur AAC de Windows manque (éditions « N »), le son est écrit dans un `.wav` à côté.
- En Rust, sans ffmpeg : H.264 par OpenH264 (compilé depuis ses sources, profil High), AV1 par
  rav1e, multiplexage MP4 écrit à la main. Le VBR 2 passes met les images de côté dans un fichier
  temporaire à côté de la vidéo (effacé à la fin) : une passe d'analyse mesure la complexité de
  chaque seconde, la seconde passe y répartit le débit. Le HEVC n'a pas d'encodeur intégré : il
  passe toujours par ffmpeg (NVENC, AMF, Quick Sync ou x265).

<a id="materiaux-du-jeu"></a>

## Matériaux du jeu

**Matériaux du jeu** : en plus de la couleur (`_C`), le rendu utilise les cartes du jeu :
- `_N`, le relief (normal map) : coutures, plaques, rivets ;
- `_S`, la brillance : métal, brillance et occlusion des reflets ;
- le canal B de `_S`, les zones lumineuses : LED, emblèmes et voyants des armes.
  Leur couleur est celle de `_C` seule (ni camouflage, ni détail répété) ; une LED peinte
  sombre et saturée (turquoise VS, rouge TR, jaune NC) est ramenée vers sa pleine intensité, puis
  portée au-delà du seuil du bloom (×4) : elle brille en néon, auréolée. L'occlusion ambiante
  n'assombrit pas ces lumières. Sur le décor (néons, voyants des bases), l'éclat suit la règle du
  jeu et garde la couleur peinte ; avec le ciel d'une carte, il faiblit en plein jour et ressort à
  l'aube et la nuit.
- **Armures Auraxium** (`Look001Upgrade02_Auraxium`) : métal liquide comme dans le jeu, chrome
  noir face à la caméra, flammes aux couleurs de la faction sur les bords (rouge TR, bleu et or
  NC, violet et turquoise VS), marbrées et en relief, qui ondulent avec la timeline (version
  haute qualité du shader du jeu). Les armes Auraxium (`Weapon_*_Auraxium`), avec leurs propres
  réglages, et les garnitures Auraxium des véhicules (`*_Attachment_LitTrim*_Auraxium` : Prowler,
  Sunderer, Galaxy, quad…) ont le même métal. Les Biolabs sont montrés sans
  la décoration de fin d'année (Auraximas) que les fichiers de 2019 ont encore. Pour la remettre sur
  l'un d'eux (nervures en or, neige à l'intérieur), clic droit sur le Biolab lui-même (dôme, pieds,
  sol intérieur…, pas le terrain autour) puis « ❄ Biolab enneigé (Auraximas) » : le choix est
  enregistré avec le projet.
- **Chenilles des chars** (matériau `TankTread` : Prowler, Vanguard, Lightning, Colossus) :
  elles défilent quand le véhicule se déplace d'une clé de position à l'autre, en marche avant
  comme en marche arrière, sans patiner sur le sol ; un glissement de côté ne les fait pas
  tourner.

Le relief et les lumières se coupent dans la fenêtre Qualité graphique (et en capture avec
`--no-relief` et `--no-emissive` ; `--emissive 1.5` règle leur intensité).

<a id="qualite-graphique"></a>

## Qualité graphique

**Qualité graphique** (Affichage > ⚙ Qualité graphique…), dans l'esprit des options du jeu :
- **anticrénelage** : MSAA (désactivé, 2×, 4× ou 8× selon la carte graphique), **FXAA** sur
  l'image finale (en plus du MSAA, ou à sa place) et **reflets lissés** (les reflets du soleil
  ne scintillent plus sur le relief fin, les courbures et l'eau lointaine) ;
- résolution de la vue (50 à 200 %), ombres (désactivées,
  basse 1024 à bords nets, moyenne 2048, haute 4096, ultra 4096 avec bords plus doux) ;
- textures (pleine résolution, ou 1/2, 1/4, 1/8), relief et lumières des textures (avec leur
  intensité, 0 à 3), luminosité ;
- **filtrage bicubique des gros plans** : là où un texel couvre plusieurs pixels, la couleur,
  le relief et la brillance sont filtrés en Catmull-Rom au lieu du bilinéaire (plus de
  losanges ni de flou en escalier) ;
- **netteté des textures** : dans une image suréchantillonnée (export, vue au-delà de 100 %),
  des niveaux de texture plus fins sont lus (jusqu'à un niveau de mip) ;
- **bloom** : halo autour des zones très lumineuses (LED, emblèmes, voyants des armes). Sur une
  carte avec l'ambiance « Jeu », il est discret comme dans le jeu ; 0 si vous jouez sans bloom ;
- **occlusion ambiante** : assombrissement des creux (aisselles, plis, dessous des plaques, pied des
  touffes d'herbe), avec sa taille ;
- **reflets d'écran** : les sols et métaux lisses du décor reflètent légèrement ce qui est visible à
  l'image, personnages compris (réglage « SSLR » du jeu) ; coupés dans « Aperçu » ;
- **particules** : nombre de particules d'ambiance (×0,5 à ×1,5, en plus de la densité du décor) ;
- **terrain** : distance jusqu'où le détail du sol et de la roche est visible (60 à 350 m) ;
- **flore** : en qualité haute, les bords des feuillages sont lissés par le MSAA ; en basse,
  découpe nette d'origine ;
- **eau** : en qualité haute, houle animée (avec la timeline) qui reflète le ciel de la carte ;
  en basse, rides fixes et reflet de l'ambiance ;
- trois préréglages : **Aperçu** (vue à 75 %, ombres moyennes, textures 1/2, sans occlusion,
  terrain et particules moyens), **Équilibré** (par défaut) et **Rendu final** (ombres et
  terrain ultra).

Photos et vidéos utilisent « Rendu final » quelle que soit la qualité de la vue (case à
décocher pour garder celle de la vue), avec un suréchantillonnage réglable : l'image est
rendue 2× (par défaut), 3× ou 4× plus grande, puis réduite. Ces réglages sont des préférences de la machine,
enregistrées avec la configuration du studio, pas dans le projet.

<a id="soleil"></a>

## Soleil

**Soleil** (menu Affichage) : azimut, hauteur au-dessus de l'horizon, couleur et intensité,
avec cinq préréglages (Studio, Midi, Matin, Coucher, Nuit). Un disque à rayons montre sa
direction dans la vue de travail (désactivable) ; il n'apparaît ni dans la vue de prise ni dans
les exports. Les réglages sont enregistrés dans le projet ; « Studio » est la lumière d'origine.
Le soleil s'anime comme la caméra de prise : « 🔑 Clé de soleil » (menu Affichage, ou
« ☀ Soleil » dans la timeline) pose une clé à l'image courante. Dès qu'il a des clés, tout
réglage du soleil (préréglage compris) pose une clé à l'image courante. Les clés apparaissent
sur la piste « ☀ Soleil » de la timeline : glisser pour déplacer, clic droit pour supprimer. Après la
dernière clé supprimée, le soleil reste fixe là où elle le mettait. Entre deux clés, l'azimut
tourne par le plus court chemin ; l'interpolation suit le choix de la timeline (lissée,
linéaire, palier). Annuler / rétablir couvre les clés de soleil.

<a id="ombres"></a>

## Ombres

**Ombres** (menu Affichage) : le soleil projette l'ombre des personnages sur eux-mêmes, entre
eux et sur le sol. Le sol est invisible et ne montre que l'ombre, dont l'opacité se règle
(« Ombre au sol »). Dans un décor, cette opacité assombrit aussi le sol du décor sous l'ombre
des personnages (et pas seulement la lumière directe du soleil), là où le soleil arrive.
Sous une canopée dense (Hossin) ou derrière un bâtiment, un soleil bas (Matin, Coucher, Nuit)
laisse les personnages dans l'ombre du décor : seule l'ambiance les éclaire, sans reflet du
soleil. Décocher « Le décor ombre les personnages » les garde éclairés par le soleil (éclairage
de cinéma) ; le sol et le décor restent ombrés. Ces réglages sont enregistrés dans le projet ;
photos et vidéos en tiennent compte.

<a id="ambiances"></a>

## Ambiances

**Ambiances** (menu Affichage > Ambiance) : l'éclairage d'ambiance et les reflets viennent d'un
panorama du jeu au lieu du dôme gris du studio. Au choix : Indar (canyons), Indar (savane),
Amerish, Esamir, Nexus, le dôme ciel bleu ou l'ambiance extérieure par défaut. Indar n'a pas
de `indar_ambient_c.dds` : ses panoramas s'appellent `indar_canyons_c.dds` (celui que cite
la `<Probe>` de `sky_Indar.xml`) et `indar_highlands_c.dds` (hauts plateaux, arbres de la
savane). L'orientation (rotation du panorama) et l'intensité se
règlent, et l'ambiance est enregistrée dans le projet. L'intensité agit aussi en mode Studio
(dôme et lumière de remplissage), ce qui permet d'assombrir une scène de nuit.
La couleur de fond (vue, photos, vidéos) se règle dans la même section ; elle est enregistrée
dans le projet (« ↺ » revient au gris d'origine).
Orientation, intensité et fond s'animent comme le soleil : « 🔑 Clé d'ambiance » dans le menu,
puis tout réglage pose une clé à l'image courante. Les clés apparaissent sur la piste
« 🌄 Ambiance » de la timeline (glisser, clic droit). Le choix du panorama, lui, ne s'anime pas.

<a id="decor-des-cartes"></a>

## Décor des cartes

**Décor des cartes** (menu Décor > « 🗺 Choisir une carte et un lieu… ») : les bâtiments, props,
rochers et la végétation que le jeu place sur Indar, Amerish, Esamir, Hossin, la VR, le tutoriel
et `quickload`.
- Si le dossier du **jeu actuel** est indiqué (**Fichier > Changer de dossier de jeu…**), les cartes
  sont celles d'aujourd'hui, avec Oshur, Nexus, le Sanctuaire et Outfit Wars en plus. La case
  **Carte de 2019** revient à l'ancienne carte.
- La vue d'ensemble de la carte est assemblée à partir des tuiles du terrain ; les objets y sont
  marqués en orangé pour repérer les bases. Un clic choisit le lieu, la molette zoome.
- Tout ce qui se trouve dans le rayon choisi (30 à 1 000 m) est chargé en arrière-plan, avec ou
  sans la végétation. Le lieu devient l'origine de la scène, là où se trouvent les personnages.
- La végétation comprend la flore du sol, posée par le jeu plante par plante (herbes, fougères,
  broméliacées, quenouilles, nénuphars sur l'eau d'Hossin, galets d'Amerish…) avec la teinte
  propre à chaque plante. Comme dans le jeu, elle suit la caméra : elle est posée jusqu'à 60 m
  autour de la vue de travail et de la caméra de prise (et de la caméra de l'export), où
  qu'elles aillent, et reposée quand l'une s'éloigne de 20 m.
- Le terrain du jeu est chargé avec le décor (case « Terrain ») : relief détaillé (un point tous
  les 2 m, textures de 25 cm par pixel) dans le rayon, plus grossier (8 m) jusqu'à l'horizon,
  à 2,5 km. La hauteur du terrain au lieu choisi est ramenée à la grille : les personnages ont
  les pieds au sol. Décochez « Hauteur du sol automatique » pour la régler à la main (sur un toit
  ou un pad du Biolab, par exemple) : sur le décor déjà chargé à ce lieu, le décor, le terrain et
  le brouillard se décalent en direct pendant qu'on fait glisser la valeur, sans rechargement.
  Sans terrain, elle est estimée d'après les objets posés près du lieu.
- Le sol prend le relief fin rangé dans les textures du terrain (une normale tous les 25 cm, plus
  précise que le maillage) et, de près (jusqu'à 240 m environ, réglable avec la qualité du
  terrain), la texture de détail de ses écosystèmes, mélangés au mètre près comme dans le jeu :
  herbe sèche ou verte, terre tassée, piste, cailloux, roche… Le mélange reprend le shader du
  jeu (`Terrain5LayerLod`, lu dans ses shaders DX11) : chaque détail garde sa couleur (brins
  d'herbe, graviers), son relief et son spéculaire (glace et boue brillantes, terre mate),
  bornés par les réglages de l'écosystème dans le `.zone`. Il est projeté sur le plan que la
  pente regarde le plus (dessus ou côté), avec un fondu vers un second plan près des arêtes
  seulement : les falaises de glace d'Esamir gardent leurs aiguilles, sans traînées. Entre
  deux écosystèmes, la hauteur de mélange fait percer les cailloux et les touffes avant les
  creux, avec le contraste propre à chaque écosystème : la limite est découpée, pas fondue.
  La teinte que le jeu pose sur le détail (une couleur par sommet, absente des chunks) est
  retrouvée à partir de la couleur cuite du terrain : de près comme de loin, le sol garde la
  même couleur moyenne.
- L'eau des décors (ruisseaux du Biolab, bassins d'Amerish, marais d'Hossin, mer d'Indar…) est
  rendue comme une surface sombre qui reflète le ciel de la carte, avec une houle animée
  (qualité « Eau » haute), ou l'ambiance avec des rides fixes (qualité basse). Elle est
  **transparente** comme dans le jeu (shader `Water2013`, lu dans ses shaders DX11) : le fond,
  les galets et les herbes immergées se devinent à travers, l'eau s'assombrit avec la profondeur
  (opaque à 25 m de fond) et s'efface sur les derniers centimètres au bord. Les algues des
  marais restent opaques. Sous la surface, la mer et les rivières prennent la couleur que leur
  donne le jeu, avec les **caustiques** du fond (et leurs éclats en mer), et la mer a son
  **écume** le long des berges. Le fond vu à travers ondule légèrement (**réfraction**), surtout
  près de la caméra.
- Avec les **cartes récentes** du jeu (2026), les lacs et les mares suivent la nouvelle eau du jeu :
  fond visible, rides qui défilent, reflet plus discret du ciel. Le grand lac d'Esamir apparaît, où que soit le centre du décor. Les rivières gardent
  l'ancien rendu.
- Les **marais d'Hossin et d'Amerish** (matériau `SwampWater`) prennent les textures du jeu :
  une eau sombre et trouble, mouchetée d'algues presque aussi sombres
  (`Hossin_Props_Water_Algae_OC.dds`), qui se distinguent surtout par leur reflet : l'eau libre
  renvoie le ciel, le soleil bas et la lumière des bulbes, les algues non. Une écume de bulles
  (`water_foam_algae_C.dds`) borde les rives, les rides glissent avec la timeline, et des ronds
  dans l'eau (gouttes, poissons) naissent et s'élargissent çà et là sur l'eau libre (qualité
  « Eau » haute). Le fond compte aussi, comme dans le jeu : une dalle de béton immergée brille
  plus que la vase.

  ![Marais d'Hossin](eau_hossin.png)
- **Marcher dans l'eau** : un personnage qui avance dans l'eau du décor (jusqu'à 1,6 m de
  fond) l'anime comme en jeu. Derrière ses jambes, l'eau est brassée : laiteuse, couverte
  d'écume en plaques qui se clairsème et retombe en deux ou trois secondes, agitée de remous.
  Des ronds partent de ses jambes au rythme des pas et s'élargissent (en sillage en V quand il
  court). Dans les marais, il écarte les algues : le chenal ouvert, bordé d'un bourrelet
  d'algues repoussées, se referme lentement (une dizaine de secondes). Debout sans bouger, il
  ne laisse qu'une petite clairière dans les algues et de légers ronds. Sa tenue est mouillée
  sous la ligne d'eau, plus sombre et plus brillante, et plus haut quand il court
  (éclaboussures). Le sillage est relu dans la timeline : la lecture, les photos et les vidéos
  donnent le même, à n'importe quelle image.

  ![Soldat qui court dans le marais d'Hossin](sillage_hossin.png)
- Le décor est dessiné par instances (une matrice par objet, un appel de dessin par modèle) et
  projette ses ombres sur les personnages. « Ombres du décor sur » règle la zone où elles
  sont précises ; au-delà, des ombres plus floues continuent jusqu'à 1,5 km. Les arbres et
  les buissons portent une ombre découpée feuille à feuille ; l'herbe n'en porte pas, comme dans
  le jeu.
- Le ciel de la carte (dôme peint par le jeu pour chaque continent) est dessiné derrière le
  décor. Dans le menu Décor, « Ciel de la carte » l'affiche ou le masque, et le curseur
  « heure » choisit le moment de la journée : nuit, aube, plein jour ou coucher.
- Le ciel a aussi ses **astres** et ses **nuages**, lus dans les fichiers du jeu pour chaque
  carte : le disque du soleil (la lune la nuit), les planètes (la grosse planète pâle et la
  petite d'Esamir, celles d'Indar, dont le jour ne laisse qu'un croissant…), les fonds d'étoiles qui s'allument la nuit, et la couche de
  nuages du jeu (cumulus et stratus animés, éclairés par le soleil, liseré clair à contre-jour).
  Si le dossier du jeu actuel est donné, Amerish, Esamir et Hossin prennent leur ciel d'aujourd'hui, avec
  l'**aurore** d'Esamir, vive la nuit et pâle le jour. Le disque du soleil suit la lumière du studio : il reste là où sont
  les ombres, même avec un soleil réglé à la main ou animé. Les nuages défilent avec la timeline,
  et cachent le soleil quand ils passent devant.
  Comme dans le jeu, les cumulus font de l'**ombre au sol** : leurs taches passent sur le décor
  et les personnages, plus ou moins sombres selon la carte et l'heure.

![Ciel d'Esamir à 7 h, 13 h et 23 h](ciel_esamir.png) ![Ciel d'Indar à 7 h, 13 h et 23 h](ciel_indar.png)
- Avec « Le soleil suit l'heure » (coché par défaut), l'heure règle aussi le soleil comme dans
  le jeu : direction, couleur et force (la lune, bleutée et faible, la nuit), ainsi que la
  lumière ambiante. Le terrain s'assombrit donc la nuit. Si le soleil est animé, une clé est
  posée à l'image courante. Décochez pour régler le soleil à la main.
- Avec le ciel de la carte affiché, les boutons de soleil Midi, Matin, Coucher et Nuit (lune)
  mettent le ciel à 13 h, 7 h, 20 h et 0 h (soleil qui suit l'heure) : dôme, lune, brouillard
  et étalonnage vont avec la lumière. « Studio » reste un réglage à la main.
- **Lumière ambiante du ciel** (menu Décor, cochée pour un nouveau décor) : la lumière d'ambiance
  et les reflets viennent du ciel de la carte à l'heure choisie (dôme, relief lointain du
  continent, brume), à la place de l'ambiance du menu Éclairage, dont seule l'intensité compte
  encore. Les projets enregistrés avant ce réglage gardent leur ambiance.
- « Brouillard » reprend le brouillard de la carte avec le calcul du jeu : plus dense près du
  sol, il prend la couleur du ciel dans la direction du regard et la lumière du soleil qu'il
  diffuse (poussière orangée sur Indar, brume rose au coucher sur Esamir). Au loin, le décor se
  fond dans le ciel avant le bord du terrain chargé. Le curseur « densité » le renforce ou
  l'allège.
- « Rayons du soleil » (le « Fog Shadows » du jeu) : la brume éclairée par le soleil est coupée
  par l'ombre des arbres, des bâtiments, du relief et des personnages, jusqu'au bout
  des ombres lointaines. À 1×, c'est le rendu du jeu ; au-delà, l'air s'éclaire
  davantage. Sans brouillard, l'air seul fait les faisceaux.
- **Auréole du soleil** bas : le ciel s'éclaircit autour du soleil au lever et au coucher, sur
  les cartes dont le ciel le prévoit (`<Lens><Haze SunStr>` : Amerish, Esamir, Nexus).
- « Nuages, brume et sol » : quantité de cumulus et de stratus, clarté des nuages, couleurs du
  terrain, part de la brume dans la lumière du ciel (1× partout : le jeu).
- Sur Indar, le bouton **Ambiance d'Indar personnelle** applique les réglages faits dans
  PlanetSideLocal (image plus claire et plus chaude, brume plus dense, gros cumulus, sol plus
  coloré) ; **Comme le jeu** les retire. Les deux règlent aussi l'exposition et la température du
  post-traitement.
- **Lampes du décor** (menu Décor) : les lampes, néons et projecteurs que le jeu place sur la
  carte éclairent le sol, les bâtiments et les personnages autour d'eux, surtout visibles la
  nuit (piste des Tech Plants sous ses arches, par exemple). Les 128 plus proches de la caméra
  parmi celles qui éclairent le champ comptent (celles en limite entrent et sortent en fondu), sans ombre (leurs portées sont courtes : 10 m en médiane). Le curseur « force »
  les renforce ou les atténue ; le réglage est enregistré dans le projet. Avec le ciel de la carte,
  elles suivent l'heure comme dans le jeu : discrètes le jour, fortes à l'aube et la nuit.
- **Plantes dans le vent** : arbres, buissons, fougères et herbes se balancent. Le poids de
  chaque sommet vient du jeu (couleur des sommets des feuillages et des troncs : nul au pied,
  jusqu'à 0,4 dans les couronnes ; selon la hauteur pour les herbes de la flore du sol), le
  rythme du vent de la carte (`<Wind><Sway>` de son ciel : des rafales tous les 90 m qui
  avancent à 14 m/s sur Indar, Amerish et Hossin, plus larges et plus rapides sur Esamir). Le
  mouvement est celui des shaders du jeu : un bruit 3D qui défile dans le vent. Les ombres
  suivent. Le mouvement suit la timeline (lecture, photos et vidéos identiques). Les
  curseurs « vent » et « direction du vent » du menu Particules règlent sa force (0 : plantes
  immobiles) et sa direction, même sans particules.
- **Balises rouges** : les antennes de communication et les tours d'avant-poste ont leurs feux
  d'obstacle, lus dans les effets du jeu (`Lights_CommunicationEquip_*_red.xml`,
  `Lights_OutpostTower_red.xml`) : un point rouge au sommet du mât et au bout des bras, qui
  s'allume une demi-seconde toutes les secondes et demie et grossit avec la distance pour rester
  visible de loin (jusqu'à 800 m). Quand les effets du décor sont affichés, ce sont les feux
  d'origine du jeu qui jouent à la place.
- **Effets du décor** (menu Décor, case à cocher) : les effets animés que le jeu joue sur la carte,
  lus dans ses fichiers (`.fxd` et `.xml`) : ascenseurs gravitationnels, sauteurs, dépôts de
  munitions, hologrammes, geysers et spores d'Esamir, panache du Hardline, bulbes et feuilles
  d'Hossin, cascades d'Amerish, fumées, étincelles, insectes, sable et neige soufflés au ras du sol…
  Leurs lumières éclairent la scène. Ils suivent la timeline : la vue, les photos et les vidéos
  montrent la même chose. La case est cochée pour un nouveau décor, et décochée dans les
  projets enregistrés avant cette option, qui gardent leur aspect.
- **Matériaux lumineux** : les écrans holographiques des consoles et des murs de moniteurs
  (`BumpRigidHologram*`), les ampoules unies (`SimpleEmissive`) et la grille des bacs du Biolab
  (`GlowBlend*`) ajoutent leur lumière au lieu d'être éclairés comme une surface mate ; le noir y
  est transparent. Les panneaux des portails de distorsion et des arbres corrompus d'Esamir
  (`Glow`) sont opaques et sombres, parcourus d'impulsions qui suivent la timeline, comme dans le
  jeu. Tous suivent l'intensité des zones émissives (qualité graphique).
- **Boucliers** : les dômes des portails de distorsion et des bases (`ForceField`) ont leurs
  éclairs animés et leur halo là où ils touchent le décor, les portes IFF leur vitre teintée à la
  couleur de la faction (`ForceField_planar`), comme dans les shaders du jeu. Le bouclier du stand
  de tir de la VR et le faisceau des antennes d'Esamir (`AdditiveGlow`) aussi. Le décor vu à
  travers les boucliers ondule (**distorsion**), surtout sur leurs bords rasants. Ils bougent avec
  la timeline, et les acteurs ajoutés à la scène ont le même rendu.
- Le décor se masque ou se retire depuis le menu, et il est enregistré dans le projet.
- **Particules d'ambiance** (menu Décor > Particules) : feuilles vertes qui tombent en
  tournoyant sur Hossin, vent de sable sur Indar (nuages de poussière au ras du sol, grains
  filant en traînées, brindilles sèches), neige sur Esamir (flocons proches et lointains, neige
  soufflée au sol), papillons verts lumineux sur Amerish (ils battent des ailes en tournant à
  quelques mètres du sol, et luisent la nuit). « Auto » prend l'effet du continent du décor affiché ;
  on peut aussi forcer un effet, même sans décor. La densité, la force et la direction du vent
  et la taille se règlent ; tout est enregistré dans le projet.
  - Les textures sont celles des effets du jeu (`leaves_strip_02.dds`, `Sand.dds`,
    `leaves_desert.dds`, `snow_strip.dds`, `smoke_mist.dds`, `Bugs_Butterflies_strip.dds`), et
    les tailles et vitesses reprennent les ordres de grandeur de leurs `.xml`
    (`Leaves_green_HossinTreeBig_30m_loop`, `Sand_GroundCover`, `Leaves_Desert_Blowing`,
    `Snow_Blowing_01`, `Nexus_Snow_Standard_01`, `Bugs_Butterflies_01`).
  - Les particules suivent le temps de la timeline : elles bougent pendant la lecture, sont
    figées sur une image arrêtée, et l'export vidéo montre exactement les mêmes.
  - Elles sont éclairées par le soleil et l'ambiance, reçoivent les ombres du décor et prennent
    le brouillard de la carte. Elles ne savent pas ce qui est dedans ou dehors : il neige aussi
    sous un toit (choisir « Aucune » pour une scène d'intérieur).

![Feuilles sur Hossin](particules_hossin.png) ![Vent de sable sur Indar](particules_indar.png)
![Neige sur Esamir](particules_esamir.png)

![La Couronne, Indar](decor_crown.png) ![Dans une base d'Indar](decor_base.png)
![Hossin jusqu'à l'horizon](decor_hossin.png) ![Vue d'ensemble d'Indar](carte_indar.png)

<a id="annuler-retablir"></a>

## Annuler / rétablir

**Annuler / rétablir**, et projets sauvegardés en `.psproj` (JSON) dans `Documents/PlanetStudio`.

<a id="premier-lancement"></a>

## Premier lancement et mises à jour

Au premier lancement, PlanetStudio demande un dossier de PlanetSide 2 (bouton **Parcourir…**) : le jeu
actuel ou la version 2019 (voir [Fichiers du jeu](../README.fr.md#fichiers-du-jeu)). Il ne cherche jamais le jeu tout seul sur le disque. Le chemin est retenu dans
`%APPDATA%/PlanetStudio/config.json` et se change dans **Fichier > Changer de dossier de jeu…**.
Pour utiliser le jeu actuel seul, indique son dossier dans les deux champs de la fenêtre. Pour le combiner
avec la version 2019, indique-le seulement sous **Jeu actuel** : les cartes sont alors celles d'aujourd'hui, avec leurs bâtiments, leur
terrain et leurs textures. Les personnages et les animations restent ceux de 2019. Le studio lit ce dossier sans rien y écrire.
PlanetStudio indexe ensuite les noms de fichiers une seule fois (environ 158 000 noms pour 170 000
fichiers), puis les garde en cache dans `%APPDATA%/PlanetStudio`, dans les fichiers `namelist*.txt`.

L'interface existe en français et en anglais. Au premier lancement, elle suit la langue de Windows ;
elle se change dans le menu **🌐 Langue / Language** (choix retenu dans `config.json`).

Au démarrage, PlanetStudio demande à GitHub s'il existe une version plus récente dans les
[Releases](https://github.com/WowiLoveSchwepps/PlanetStudio/releases). Rien ne s'installe sans ton
accord : une fenêtre présente les nouveautés et les corrections, avec deux choix, **Mettre à jour** ou
**Rester** sur ta version. Elle revient au prochain démarrage, sauf si tu coches **Ne plus me proposer
cette version** ; **Aide > Rechercher des mises à jour** la rouvre à tout moment. La mise à jour
télécharge l'archive, vérifie son empreinte SHA-256, remplace l'exécutable, puis s'applique au
redémarrage. La vérification se désactive dans **Aide > Vérifier au démarrage**. Une version compilée
depuis les sources ne se met jamais à jour toute seule.

<a id="raccourcis"></a>

## Raccourcis et caméra de vol

Le menu **Aide** ouvre une fenêtre à trois onglets : *Prise en main* (six étapes, avec les
touches actuellement réglées), *Souris et caméras*, et *Raccourcis*, où chaque touche se change :
clic sur la touche, puis appui sur la nouvelle (Échap annule, clic droit efface). Chaque action
accepte deux touches ; une touche déjà prise est retirée de l'autre action. Les réglages sont
enregistrés dans `%APPDATA%/PlanetStudio/config.json`. Les touches de déplacement sont lues par
leur position sur le clavier (Z/Q/S/D en AZERTY = W/A/S/D en QWERTY).

La caméra se pilote comme un drone ou la caméra d'observateur d'un jeu : clic droit tenu pour
regarder, Z/Q/S/D pour voler dans la direction du regard. Le vol accélère et freine en douceur. Le
menu 🚁 en haut de la vue règle la vitesse, la sensibilité de la souris, l'inertie et l'inversion
verticale (enregistrées dans la configuration).

<a id="limites"></a>

## Limites actuelles et pistes

- Skins : `Helmet_NC_Male_All_Look013` figure dans la liste mais son maillage
  (`_LOD0.dme`) n'existe pas dans les archives ; le choisir affiche une erreur. Le
  lance-roquettes Auraxium (`Weapon_Common_RocketLauncher001_Auraxium`, matériau
  `Model_RigidSkinned_2Overlay` avec une table `Auraxium_4.dds`) garde le rendu d'un modèle
  ordinaire. Dans
  l'inspecteur, seule la première pièce d'armure et le premier casque fusionnés sur le
  corps sont remplacés (un soldat monté à la main avec deux armures garde la seconde).
- Le rendu reste simplifié : un seul soleil, plus l'ambiance. Le fond
  est une couleur unie (pas de ciel en dégradé) et la grille garde sa couleur la nuit. L'ombre au sol suppose un sol plat à y = 0.
  Restent à faire le relief de détail répété (`Shared_Characters_*`, choisi par
  `_DS`) et l'affichage du
  panorama en fond (il ne fait que 256×128 pixels, trop flou pour un décor).
- Son : seuls les tirs, leurs impacts et les pas s'entendent (ni véhicules, ni ambiance, ni sifflement
  des roquettes, ni moteurs des MAX). Un personnage qui flotte au-dessus du sol ou s'y enfonce n'a pas
  de bruits de pas. Sur place, une course peut sonner comme une marche. Le jeu ne
  précise pas la matière de certains objets (conteneurs, passerelles des murs modulaires) : selon sa
  table, une balle y laisse un trou de métal mais un pas y sonne comme sur de la terre. Aucune table du jeu ne relie une arme à son bruit : il est déduit de sa famille, de
  son empire et de sa cadence, et peut donc être celui d'une arme voisine. L'écho est celui des sons
  du jeu, pas du lieu, et aucun obstacle n'étouffe le son. Un son lointain n'arrive pas en retard :
  il reste calé sur l'image.
- Tirs : le client ne dit pas quels effets utilise une arme, ils sont donc déduits de son nom. La
  vitesse des balles et la dispersion sont des valeurs du studio, et la lumière du flash est plus
  forte que celle du jeu, qui ne se verrait pas. Au-delà du rayon de chargement (1 km au
  plus), la matière du sol est inconnue : c'est celle, habituelle, de la carte. « Se
  tourner et tirer ici » ne tourne le corps qu'autour de la verticale : pour une cible en hauteur ou
  aux pieds du soldat, retouchez la pose.
- Grenades : le geste, les effets, les bruits, la mèche et la vitesse la plus forte sont ceux du jeu ;
  les rebonds sont des valeurs du studio. L'effet est déduit du nom du modèle. L'eau n'arrête pas une
  grenade, et l'explosion ne pousse ni ne blesse personne.
- Les camouflages ne s'appliquent qu'aux matériaux de personnage qui ont un emplacement de
  camouflage et une carte de relief ; les véhicules ne sont pas couverts. Un changement de
  camouflage ou de décalcomanie ne passe pas par Annuler / rétablir. La décalcomanie ne se
  déplace pas (pas de réglage de position, d'échelle ou de rotation).
- Terrain : la teinte du jeu sur le détail (couleur par sommet, que les chunks ne contiennent pas)
  est déduite de la couleur cuite du terrain, à 2 m près ; au-delà de la distance du détail, le
  spéculaire est une moyenne des écosystèmes. Sans `.cnk0`, le studio revient à un détail de sol
  et un de roche par quart de 128 m, estompé sur 16 m au bord des quarts voisins qui en ont un
  autre.
- Pas encore lus : les niveaux de détail des objets (toujours le modèle de base). `flcli audit`
  liste, carte par carte, les effets et les matériaux du décor, et ce qui ne peut pas s'afficher.
- Effets du décor : ils ne jouent que sur les objets de la carte, pas sur les acteurs ajoutés à la
  scène. Au plus 256 exemplaires de chaque effet sont dessinés, les plus proches de la caméra. Ceux
  que le jeu lance au hasard autour du joueur (sable, neige, feuilles) sont tirés autrement : leur
  densité est la même, mais leurs places ne dépendent que du temps et de la caméra, pour que deux
  exports soient identiques. Leurs projecteurs n'ont pas d'ombre. L'effet des Auraximas n'est pas
  joué.
- Les particules d'ambiance ne lisent pas les `.xml` d'effets : leurs couches sont décrites dans
  `particles.rs`, d'après eux. L'eau ne reflète que le ciel, pas les objets ni le terrain (pas de
  réflexions en espace écran ni planaires). Les reflets des objets eux-mêmes ne viennent que de l'ambiance.
- Certains véhicules sont composés de plusieurs `.adr` (châssis, tourelle…) qu'il faut ajouter et
  attacher séparément.
