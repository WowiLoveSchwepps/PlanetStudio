# PlanetStudio

*[English version](README.md)*

Un studio d'animation pour **PlanetSide 2**, dans l'esprit de Source Filmmaker. Place des soldats sur
les cartes du jeu, pose-les, anime-les, filme la scène, puis exporte une photo ou une vidéo.
PlanetStudio lit directement les archives du jeu : il n'y a rien à extraire à la main.

![PlanetStudio : une escouade sur Indar, avec le moniteur de la caméra de prise et la timeline](docs/img/fr/overview.webp)

**[Télécharger pour Windows](https://github.com/WowiLoveSchwepps/PlanetStudio/releases)** ·
[Site web](https://wowiloveschwepps.github.io/PlanetStudio/fr/) ·
[Choisir les fichiers du jeu](#fichiers-du-jeu) ·
[Guide détaillé](docs/guide.fr.md) · [Discord](https://discord.gg/PmNbcgfnD)

## Sommaire

**Pour commencer**

- [Télécharger et lancer](#télécharger-et-lancer)
- [Fichiers du jeu : jeu actuel ou version 2019](#fichiers-du-jeu)
- [Mises à jour](#mises-à-jour)

**Ce qu'on peut faire**

- [Construire sa scène](#construire-sa-scène)
  - [Parcourir les assets du jeu](#navigateur-dassets)
  - [Ajouter des objets de base](#objets-de-base)
  - [Créer un soldat et changer ses skins](#creer-un-soldat)
  - [Attacher une arme ou une pièce d'armure](#liens-entre-acteurs)
  - [Mettre un camouflage](#camouflages)
  - [Mettre une décalcomanie](#decalcomanies)
- [Poser et animer](#poser-et-animer)
  - [Poser un personnage](#pose)
  - [Copier une pose, la mettre en miroir](#copier-coller-de-pose)
  - [Tourner et déplacer la grille au sol](#grille-au-sol)
  - [Déplacer un personnage et le faire marcher](#deplacer-un-personnage)
  - [Animer sur la timeline](#timeline)
  - [Utiliser les animations du jeu](#animations-du-jeu)
  - [Mélanger des animations](#melange-danimations)
  - [Importer des animations Mixamo (FBX)](#animations-fbx)
  - [Faire danser tout un groupe](#danses-de-groupe)
- [Combat et son](#combat-et-son)
  - [Tirer](#tirs)
  - [Ajouter des impacts](#impacts)
  - [Entendre les pas et les tirs](#bruits-de-pas)
- [Cartes, ciel et lumière](#cartes-ciel-et-lumière)
  - [Charger un lieu d'une carte](#decor-des-cartes)
  - [Choisir l'heure, le ciel et le brouillard](#ciel)
  - [Marcher dans l'eau](#eau)
  - [Ajouter de la neige, du sable ou des feuilles](#particules)
  - [Régler le soleil](#soleil), [les ombres](#ombres) et [l'ambiance](#ambiances)
- [Filmer et exporter](#filmer-et-exporter)
  - [Travailler avec deux caméras](#deux-cameras)
  - [Créer un mouvement de caméra en trois étapes](#camera-predefinie)
  - [Prendre une photo](#photo)
  - [Exporter une vidéo](#fenetre-exporter)
  - [Régler les couleurs et les effets d'objectif](#post-traitement)
  - [Retrouver les matériaux du jeu](#materiaux-du-jeu)
  - [Régler la qualité graphique](#qualite-graphique)
- [Enregistrer, annuler, personnaliser](#enregistrer-annuler-personnaliser)
  - [Enregistrer et annuler](#annuler-retablir)
  - [Changer les raccourcis](#raccourcis)

**Référence**

- [Contrôles](#contrôles)
- [Pour aller plus loin](#pour-aller-plus-loin) : guide détaillé, outils en ligne de commande,
  architecture, formats décodés, limites
- [Licence](#licence)

<a id="compiler-et-lancer"></a>

## Télécharger et lancer

1. Télécharge `PlanetStudio-windows-x64.zip` depuis les
   [Releases](https://github.com/WowiLoveSchwepps/PlanetStudio/releases).
2. Décompresse-le où tu veux et lance `planet-studio.exe`.
3. Choisis ton dossier de PlanetSide 2 avec **Parcourir…** : le jeu que tu as déjà suffit (voir
   [ci-dessous](#fichiers-du-jeu)).

L'interface est en français ou en anglais (menu **🌐 Langue / Language**).

Pour compiler depuis les sources, installe une version stable de Rust, puis :

```bash
cargo run --release -p planet-studio
```

<a id="fichiers-du-jeu"></a><a id="installer-planetside-2-version-2019"></a>

## Fichiers du jeu

PlanetStudio ne fournit aucun fichier du jeu : il lit ceux d'un dossier de PlanetSide 2 présent sur ton
PC, sans jamais les modifier. Le jeu est gratuit.

### Avec le jeu actuel (rien d'autre à télécharger)

Lance PlanetStudio, clique sur **Parcourir…** et choisis le dossier où PlanetSide 2 est installé : il
s'ouvre aussitôt. Avec Steam, c'est en général `Steam\steamapps\common\PlanetSide 2`.

**Avec PlanetStudio 0.13.0 ou plus ancien**, la fenêtre parle de la version 2019, mais le jeu actuel y marche
aussi. Choisis son dossier sous **Jeu actuel**, puis le même sous **Dossier du jeu** : sans le premier,
certaines cartes n'ont ni le bon ciel ni la bonne lumière.

<a id="version-2019"></a>

### Avec la version 2019 (facultatif)

Télécharge-la si tu veux ses personnages, ses armes et ses cartes. Elle s'ajoute au jeu actuel, ou s'utilise
seule. Cette copie ne se connecte jamais aux serveurs, et ton installation habituelle n'est pas touchée.

1. Ajoute PlanetSide 2 à ta bibliothèque Steam, sans forcément l'installer.
2. Ouvre la console Steam : tape `steam://open/console` dans la barre d'adresse de ton navigateur, ou
   dans **Exécuter** (Win + R).
3. Dans la console, tape :
   ```
   download_depot 218230 218231 1787788619403479665
   ```
4. Steam indique à la fin le dossier où il a enregistré les fichiers (dans
   `Steam\steamapps\content\app_218230\depot_218231`). Déplace ce dossier où tu veux, par exemple
   `D:\Jeux\PlanetSide 2 (2019)`.
5. Dans PlanetStudio, ouvre **Fichier > Changer de dossier de jeu…**, choisis ce dossier sous
   **Version 2019**, puis clique sur **Ouvrir**. (Avec PlanetStudio 0.13.0 ou plus ancien : mets-le sous
   **Dossier du jeu**, et le jeu actuel sous **Jeu actuel**.)

## Mises à jour

Au démarrage, PlanetStudio regarde s'il existe une version plus récente. Rien ne s'installe sans ton
accord : une fenêtre présente les nouveautés et les corrections, puis te laisse **Mettre à jour** ou
**Rester** sur ta version. La vérification se désactive dans **Aide > Vérifier au démarrage**.

[En détail](docs/guide.fr.md#premier-lancement)

---

## Construire sa scène

<a id="navigateur-dassets"></a>

### Parcourir les assets du jeu

Environ 7 600 acteurs et 12 700 modèles, rangés en personnages, armes, véhicules, objets de base et
décor. Cherche par nom, survole pour voir un aperçu, double-clique pour ajouter.

![Navigateur d'assets avec l'aperçu d'un terminal](docs/img/fr/asset-browser.webp)

[En détail](docs/guide.fr.md#navigateur-dassets)

<a id="objets-de-base"></a>

### Ajouter des objets de base

Terminaux, boucliers, tubes de réapparition, générateurs, points de capture… Ce sont les serveurs du jeu
qui les placent, ils manquent donc sur les cartes : ajoute ceux qu'il te faut, aux couleurs de la
faction voulue.

![Boucliers TR, NC et VS](docs/img/shields.webp)

[En détail](docs/guide.fr.md#objets-de-base)

<a id="creer-un-soldat"></a>

### Créer un soldat et changer ses skins

Choisis une faction (TR, NC, VS ou NSO), un sexe, une classe (MAX compris) et un visage. Puis pioche
parmi les quelque 1 960 armures et casques du jeu, affichés sous leur nom officiel, ou lance le 🎲. Les
skins d'un soldat déjà dans la scène se changent à tout moment.

![Liste des armures d'un assaut lourd TR](docs/img/fr/create-soldier.webp)

[En détail](docs/guide.fr.md#creer-un-soldat)

<a id="liens-entre-acteurs"></a>

### Attacher une arme ou une pièce d'armure

Clic droit sur un soldat, puis choisis une arme ou un outil du jeu : il le prend en main, en joue ou
baissé. Tu peux aussi lier n'importe quel objet à un os, ou fusionner un casque ou une pièce d'armure avec
le corps pour qu'ils suivent toutes ses poses.

![Une arme attachée à la main droite](docs/img/fr/links.webp)

[Armes et outils](docs/guide.fr.md#armes-en-main) · [Liens](docs/guide.fr.md#liens-entre-acteurs)

<a id="camouflages"></a>

### Mettre un camouflage

Un des quelque 160 motifs du jeu, avec son échelle, sa rotation, son intensité et son opacité. Un clic
l'applique à tous les personnages.

![Camouflage désert sur deux soldats](docs/img/fr/camos.webp)

[En détail](docs/guide.fr.md#camouflages)

<a id="decalcomanies"></a>

### Mettre une décalcomanie

Plus de 200 décalcomanies du jeu pour les épaulières, par-dessus le camouflage.

![Décalcomanie sur l'épaulière](docs/img/fr/decals.webp)

[En détail](docs/guide.fr.md#decalcomanies)

## Poser et animer

<a id="pose"></a>

### Poser un personnage

Clique sur une articulation, puis tourne-la ou déplace-la avec le gizmo, ou tape les angles.

![Rotation du coude avec le gizmo](docs/img/fr/posing.webp)

[En détail](docs/guide.fr.md#pose)

<a id="copier-coller-de-pose"></a>

### Copier une pose, la mettre en miroir

`Ctrl+C` et `Ctrl+V` passent une pose d'un personnage à l'autre, `Ctrl+Maj+V` la met en miroir. On peut
aussi coller toute une animation, ou une position.

![Menu Édition et pose en miroir](docs/img/fr/copy-pose.webp)

[En détail](docs/guide.fr.md#copier-coller-de-pose)

<a id="grille-au-sol"></a>

### Tourner et déplacer la grille au sol

Tourne la grille, aligne-la sur un personnage ou place-la sous ses pieds avec `G`, même sur un toit.

![Grille tournée et menu Affichage](docs/img/fr/grid.webp)

[En détail](docs/guide.fr.md#grille-au-sol)

<a id="deplacer-un-personnage"></a><a id="sol-et-marche"></a>

### Déplacer un personnage et le faire marcher

Fais glisser un personnage à la souris : il reste posé au sol, escaliers et toits compris. Donne-lui deux
positions sur la timeline et il marche ou court de l'une à l'autre, les pieds au sol. Le tracé indique la
distance, le temps et la vitesse.

![Tracé d'un soldat qui marche](docs/img/fr/walk.webp)

[Déplacement](docs/guide.fr.md#deplacer-un-personnage) ·
[Sol et marche automatique](docs/guide.fr.md#sol-et-marche)

<a id="timeline"></a>

### Animer sur la timeline

Chaque modification pose une clé à l'image courante. Personnages, caméra, soleil, ambiance et tirs ont
chacun leur piste ; les clés se glissent à la souris et s'effacent au clic droit.

![Timeline et ses pistes](docs/img/fr/timeline.webp)

[En détail](docs/guide.fr.md#timeline)

<a id="animations-du-jeu"></a>

### Utiliser les animations du jeu

Courses, tirs, rechargements, morts, véhicules, emotes : environ 1 300 clips à essayer sur ton
personnage, puis à écrire dans la timeline sous forme de clés modifiables.

![Aperçu d'un sprint sur un soldat](docs/img/fr/animations.webp)

[En détail](docs/guide.fr.md#animations-du-jeu)

<a id="melange-danimations"></a>

### Mélanger des animations

Remplace une animation ou ajoutes-en une par-dessus, avec un poids et des fondus, sur tout le corps ou
une moitié : les jambes d'une course avec une visée au fusil en haut, par exemple.

![Réglages du mélange](docs/img/fr/blending.webp)

[En détail](docs/guide.fr.md#melange-danimations)

<a id="animations-fbx"></a>

### Importer des animations Mixamo (FBX)

Dépose un `.fbx` de [Mixamo](https://www.mixamo.com) sur la fenêtre : l'animation est transférée sur le
squelette du soldat et se comporte comme un clip du jeu.

![Danse Mixamo sur deux soldats](docs/img/fr/fbx.webp)

[En détail](docs/guide.fr.md#animations-fbx)

<a id="danses-de-groupe"></a>

### Faire danser tout un groupe

Crée une troupe de 2 à 24 soldats qui dansent déjà, ou fais danser tous les personnages de la scène : la
danse du cheval, ou n'importe quel FBX importé.

![Troupe de sept danseurs](docs/img/fr/dances.webp)

[En détail](docs/guide.fr.md#danses-de-groupe)

## Combat et son

<a id="tirs"></a>

### Tirer

Un clic sur **🔫 Tirer**, ou un clic droit là où tu veux viser. Flamme, fumée, douilles, traçantes, recul
et impacts suivent, avec la cadence et les effets du jeu.

Le même clic droit lance une **💣 grenade** : le geste, les rebonds et l'explosion en découlent.

![Un tir et ses réglages](docs/img/fr/gunfire.webp)

[En détail](docs/guide.fr.md#tirs) · [Grenades](docs/guide.fr.md#grenades)

<a id="impacts"></a>

### Ajouter des impacts

Clic droit sur le sol, un mur ou un rocher : trous de balles, brûlures d'explosion, coups de couteau,
traces de chenilles… 70 impacts du jeu. Le menu nomme la surface (métal, roche, terre…) et propose
d'abord les impacts que le jeu y laisse.

![Menu des impacts et trous dans un mur métallique](docs/img/fr/impacts.webp)

[En détail](docs/guide.fr.md#impacts)

<a id="bruits-de-pas"></a>

### Entendre les pas et les tirs

Tirs, impacts et pas jouent les sons du jeu, selon la distance, la direction et la matière du sol, dans
la vue comme dans les vidéos exportées. Le bouton 🔊 règle les volumes.

![Réglages du son](docs/img/fr/sound.webp)

[Bruits de pas](docs/guide.fr.md#bruits-de-pas) · [Son des tirs](docs/guide.fr.md#tirs)

## Cartes, ciel et lumière

<a id="decor-des-cartes"></a>

### Charger un lieu d'une carte

Indar, Amerish, Esamir, Hossin, VR… Clique un lieu sur la carte, choisis un rayon : terrain, bâtiments,
rochers et végétation se chargent autour de tes personnages, avec les lampes et les effets animés du jeu.

![Choix d'un lieu sur Indar](docs/img/fr/map.webp)

![La Couronne, sur Indar](docs/img/crown.webp)

[En détail](docs/guide.fr.md#decor-des-cartes)

<a id="ciel"></a>

### Choisir l'heure, le ciel et le brouillard

Un curseur va de l'aube à la nuit : le soleil ou la lune, les nuages, les planètes et la lumière suivent.
Le brouillard, les rayons du soleil et les lampes ont leurs propres réglages.

![Coucher de soleil sur Indar et menu Décor](docs/img/fr/sky.webp)

![Ciel d'Esamir à 7 h, 13 h et 23 h](docs/img/sky-esamir.webp)

[En détail](docs/guide.fr.md#decor-des-cartes)

<a id="eau"></a>

### Marcher dans l'eau

Mers, rivières et marais sont rendus comme dans le jeu. Un personnage qui marche dans l'eau laisse de
l'écume et des ronds, écarte les algues et mouille sa tenue.

![Marais d'Hossin](docs/img/water.webp)

![Sillage d'un soldat qui court dans le marais](docs/img/wake.webp)

[En détail](docs/guide.fr.md#decor-des-cartes)

<a id="particules"></a>

### Ajouter de la neige, du sable ou des feuilles

Feuilles sur Hossin, vent de sable sur Indar, neige sur Esamir, papillons sur Amerish : l'effet suit la
carte, ou tu le choisis. Densité, taille et vent se règlent.

![Hossin, Indar et Esamir](docs/img/particles.webp)

[En détail](docs/guide.fr.md#decor-des-cartes)

<a id="soleil"></a><a id="ambiances"></a>

### Régler le soleil et l'ambiance

Direction, hauteur, couleur et force du soleil, avec des préréglages (Studio, Midi, Matin, Coucher,
Nuit (lune)). L'ambiance éclaire la scène avec un des panoramas du jeu. Les deux s'animent sur la timeline.

![Menu Affichage : ambiance, soleil et ombres](docs/img/fr/light.webp)

[Soleil](docs/guide.fr.md#soleil) · [Ambiances](docs/guide.fr.md#ambiances)

<a id="ombres"></a>

### Régler les ombres

Les personnages projettent leur ombre sur eux-mêmes, sur les autres et sur le sol, avec une force
réglable. Dans un décor, les bâtiments et les arbres leur font aussi de l'ombre.

![Sans ombre, soleil haut, soleil bas](docs/img/shadows.webp)

[En détail](docs/guide.fr.md#ombres)

## Filmer et exporter

<a id="deux-cameras"></a>

### Travailler avec deux caméras

Une caméra libre pour préparer la scène, et la caméra de prise qui la filme. Dans la vue de travail, un
moniteur montre toujours ce que voit la caméra de prise ; `C` passe de l'une à l'autre.

![Vue de travail, caméra de prise et son moniteur](docs/img/fr/cameras.webp)

[En détail](docs/guide.fr.md#deux-cameras)

<a id="camera-predefinie"></a>

### Créer un mouvement de caméra en trois étapes

Orbite, arc, spirale, travelling, grue, plan fixe ou caméra posée sur le casque ou l'épaule du
personnage (POV) : choisis le personnage, le mouvement et le cadrage, regarde l'aperçu en direct, valide
avec OK. Les clés restent modifiables.

![Fenêtre Caméra prédéfinie](docs/img/fr/preset-camera.webp)

[En détail](docs/guide.fr.md#camera-predefinie)

<a id="photo"></a>

### Prendre une photo

`P` enregistre l'image courante vue par la caméra de prise. L'onglet Image de la fenêtre Exporter règle le
format (PNG, JPEG, TIFF, WebP, BMP ou TGA) et la taille, jusqu'à 15360×8640.

![Fenêtre Exporter, onglet Image](docs/img/fr/photo.webp)

[En détail](docs/guide.fr.md#photo)

<a id="fenetre-exporter"></a>

### Exporter une vidéo

MP4 (H.264 jusqu'en 4K, HEVC et AV1 jusqu'en 8K), GIF ou séquence d'images, avec le son. Résolution,
images par seconde, débit et plage se règlent. Il n'y a rien d'autre à installer, sauf ffmpeg pour le HEVC,
que la fenêtre Exporter peut télécharger.

![Fenêtre Exporter, onglet Vidéo](docs/img/fr/export.webp)

[En détail](docs/guide.fr.md#fenetre-exporter)

<a id="post-traitement"></a>

### Régler les couleurs et les effets d'objectif

Exposition, contraste, température, vignettage, grain, reflets du soleil, profondeur de champ, flou de
mouvement… ou un rendu tout prêt : Neutre, Cinéma, Jeu (live).

![Fenêtre Post-traitement](docs/img/fr/post-processing.webp)

[En détail](docs/guide.fr.md#post-traitement)

<a id="materiaux-du-jeu"></a>

### Retrouver les matériaux du jeu

Le relief, la brillance et les zones lumineuses viennent des textures du jeu, jusqu'au métal liquide des
armures Auraxium et aux chenilles des chars qui roulent vraiment.

![Casque sans puis avec ses zones lumineuses](docs/img/materials.webp)

[En détail](docs/guide.fr.md#materiaux-du-jeu)

<a id="qualite-graphique"></a>

### Régler la qualité graphique

Anticrénelage, textures, ombres, bloom, occlusion, terrain, flore, eau, avec trois préréglages. Photos et
vidéos utilisent la meilleure qualité même si la vue est réglée au plus bas.

![Fenêtre Qualité graphique](docs/img/fr/quality.webp)

[En détail](docs/guide.fr.md#qualite-graphique)

## Enregistrer, annuler, personnaliser

<a id="annuler-retablir"></a>

### Enregistrer et annuler

`Ctrl+Z` et `Ctrl+Y` annulent et rétablissent, `Ctrl+S` enregistre le projet dans
`Documents/PlanetStudio`.

[En détail](docs/guide.fr.md#annuler-retablir)

<a id="raccourcis"></a>

### Changer les raccourcis

Le menu **Aide** réunit une prise en main, les commandes à la souris et tous les raccourcis : clique sur
une touche, appuie sur la nouvelle.

![Onglet Raccourcis de la fenêtre Aide](docs/img/fr/shortcuts.webp)

[En détail](docs/guide.fr.md#raccourcis)

---

## Contrôles

La caméra se pilote comme une caméra d'observateur : clic droit tenu pour regarder, Z/Q/S/D pour voler.
Le menu 🚁 de la vue règle la vitesse, la sensibilité, l'inertie et l'inversion verticale.

Touches par défaut :

| Action | Contrôle |
|---|---|
| Regarder autour (vol libre) | clic droit tenu (curseur caché) |
| Voler | Z/Q/S/D (W/A/S/D en QWERTY), A/E en tenant le clic droit ou Pg.Préc/Pg.Suiv pour descendre/monter, Maj = plus vite |
| Vitesse de vol | clic droit + molette, ou le menu 🚁 de la vue |
| Avancer / reculer d'un cran | molette |
| Orbite autour du point visé | Alt + clic gauche |
| Glisser la vue | clic milieu, ou Alt + Maj + clic |
| Lecture / pause | Espace |
| Image précédente / suivante | Flèche gauche / droite |
| Poser une clé | K |
| Marquer l'entrée / la sortie | I / O |
| Ajouter un marqueur | M |
| Gizmo rotation / translation | E / W |
| Cadrer la sélection | F |
| Placer la grille sous le personnage | G |
| Caméra de travail / de prise | C |
| Photo par la caméra de prise | P |
| Copier / coller la pose (en miroir) | Ctrl+C / Ctrl+V (Ctrl+Maj+V) |
| Annuler / rétablir | Ctrl+Z / Ctrl+Y (ou Ctrl+Maj+Z) |
| Supprimer l'acteur sélectionné | Suppr |
| Enregistrer | Ctrl+S |

## Pour aller plus loin

- [Ta première scène](docs/first-scene.fr.md) : de la scène vide à la vidéo, pas à pas
- [Guide détaillé](docs/guide.fr.md) : chaque fonctionnalité en profondeur, avec tous ses réglages
- [Aide](docs/help.fr.md) : quoi faire quand ça bloque, et les questions avant de télécharger
- [Limites actuelles et pistes](docs/guide.fr.md#limites)
- [Documentation technique](docs/technical.fr.md) :
  [outils en ligne de commande](docs/technical.fr.md#outils-en-ligne-de-commande),
  [architecture](docs/technical.fr.md#architecture),
  [formats décodés](docs/technical.fr.md#formats-décodés),
  [publier une version](docs/technical.fr.md#publier-une-version)

## Licence

PlanetStudio est un logiciel libre, distribué sous la licence
[GNU GPL version 3 ou ultérieure](LICENSE) : tu peux l'utiliser, l'étudier, le modifier et le
redistribuer, à condition que toute version redistribuée (modifiée ou non) reste sous la même licence,
avec son code source. Il est fourni sans aucune garantie.

Les bibliothèques utilisées gardent leurs propres licences (MIT, Apache-2.0, BSD, Zlib…). Leurs textes
sont joints à chaque Release dans `THIRD_PARTY_LICENSES.txt`. Les fichiers de PlanetSide 2 ne font pas
partie du projet et appartiennent à Daybreak Game Company.

PlanetStudio n'est pas affilié à Daybreak Game Company.
