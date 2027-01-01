# PlanetStudio : guide détaillé

*[English version](guide.md)* · [Retour au README](../README.fr.md) · [Documentation technique](technical.fr.md)

Chaque fonctionnalité et ses réglages. Pour débuter, suis [Ta première scène](first-scene.fr.md) ; pour une
visite rapide en images, lis le [README](../README.fr.md). Les noms de fichiers, les méthodes et les écarts
avec le jeu sont dans la [documentation technique](technical.fr.md#détails-des-fonctionnalités).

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

Le panneau de gauche liste environ 7 600 acteurs du jeu, prêts à l'emploi, rangés en personnages, armes,
véhicules, objets de base et décor. Cherche par nom, survole pour voir un aperçu, double-clique pour
ajouter.

Une case affiche à la place les 12 700 modèles bruts, sans leurs réglages de jeu.

<a id="objets-de-base"></a>

## Objets de base

Environ 570 terminaux, boucliers, portes, tubes de réapparition, générateurs, points de capture et tubes
de gravité, avec un filtre TR / NC / VS / neutres. Ce sont les serveurs du jeu qui les placent : ils
manquent donc sur les cartes, et tu les ajoutes à la main, comme un personnage.

- Terminaux et boucliers prennent les couleurs de leur faction. Les boucliers sont translucides et
  lumineux, sans ombre.
- **Brouillard au sol** : cherche « vol fog » et ajoute cette nappe de brume, large de 112 m. Déplace-la,
  agrandis-la, enfonce-la dans le terrain pour remplir un creux ou une vallée.
- Les téléporteurs ne sont pas disponibles : dans le jeu, ce n'est qu'un effet, sans modèle.

![Boucliers TR, NC et VS](boucliers_factions.png)

<a id="creer-un-soldat"></a>

## Créer un soldat

Choisis la faction (TR, NC, VS ou NSO), le sexe, la classe et le visage : PlanetStudio assemble le corps,
l'armure, la tête et le casque. Un casque intégral cache la tête, comme dans le jeu ; elle revient si tu
masques ou retires le casque.

- **Armures et casques** : environ 1 960 pièces, sous leur nom officiel en anglais (« Heavy Assault Drakon
  Armor », « Commissar Cap »). Le filtre accepte plusieurs mots, comme « drakon lit ». **🎲** tire une
  tenue au hasard, **↺** revient à celle par défaut. La classe « Base » propose les armures de toutes les
  classes.
- **MAX** : des hommes seulement, sans visage, avec une arme anti-infanterie à chaque bras. Le Defector
  des NSO garde ses mains libres. Les listes proposent leurs améliorations, leurs skins et leurs casques.
- **Robots NSO** : tape « nso », « robot » ou « defector » dans la recherche pour retrouver leurs pièces.
- **Changer les skins d'un soldat déjà créé** : sélectionne-le et ouvre la section **Skins** de
  l'inspecteur. La nouvelle pièce garde son camouflage et sa décalcomanie, et `Ctrl+Z` annule.

<a id="armes-en-main"></a>

## Armes et outils en main

Fais un clic droit sur un personnage dans la vue ou dans la liste Scène, puis **🔫 Arme ou outil…**, et
choisis ce qu'il tient. Ses bras prennent la tenue du jeu pour cet objet.

- **La liste** range les armes et les outils par genre : fusils, pistolets, lance-roquettes, couteaux,
  grenades, mines, outils de médecin, d'ingénieur et d'infiltré… Elle s'en tient à la faction du
  personnage et aux armes communes, sauf si tu coches **Toutes les factions**. Survole un nom pour voir
  l'objet.
- **En joue / Arme baissée** change la tenue d'une arme à feu. Les couteaux, les grenades et la plupart
  des outils n'en ont qu'une.
- **Changer d'arme** garde le camouflage et la décalcomanie. Les tirs déjà posés sur la timeline passent à
  la nouvelle arme, ou disparaissent si elle ne sait pas tirer (lance-flammes, armes-jouets). **✖** vide
  la main. `Ctrl+Z` annule chacun de ces changements.
- **Un MAX** a une liste par bras.
- La tenue reste pendant la marche automatique. Un os que tu as posé ou animé garde ses propres clés.

<a id="liens-entre-acteurs"></a>

## Liens entre acteurs

Deux façons de faire suivre un objet à un personnage :

- **Fusionner** une tête, un casque ou une pièce d'armure : elle suit toutes les poses du corps.
- **Attacher à un os** n'importe quel objet, par exemple à la main droite (`R_WEAPON`). Pour qu'une arme
  soit bien tenue, passe plutôt par [Armes et outils en main](#armes-en-main).

<a id="camouflages"></a>

## Camouflages

Dans l'inspecteur, section **Camouflage**, choisis les couleurs d'origine, le camouflage par défaut de
l'armure ou l'un des quelque 160 motifs du jeu. Règle son échelle, sa rotation, son intensité et son
opacité.

- Le casque et les pièces fusionnées le prennent aussi, et un bouton l'applique à tous les personnages.
- Bottes, gants, ceinture, genouillères et emblèmes gardent leurs couleurs, comme dans le jeu.
- Les combinaisons d'infiltrateur TR, VS et NSO n'en prennent pas.

<a id="decalcomanies"></a>

## Décalcomanies

Dans l'inspecteur, section **Décalcomanie**, choisis celle de l'armure ou l'une des quelque 200 du jeu, et
son opacité. Elle se pose sur les épaulières, par-dessus le camouflage.

<a id="pose"></a>

## Pose

Clique sur une articulation dans la vue, ou sur un os dans l'arbre des os. Tourne-le ensuite avec les
anneaux du gizmo, déplace-le avec les flèches, ou tape ses angles dans l'inspecteur. L'anneau blanc tourne
librement.

<a id="deplacer-un-personnage"></a>

## Déplacer un personnage à la souris

Tiens le clic gauche sur son corps, puis fais-le glisser : il suit le sol sous le curseur. Avec `Ctrl`, il
s'aimante aux carreaux de la grille. Un clic droit sur le sol propose **➕ Ajouter un soldat ici**.

<a id="copier-coller-de-pose"></a>

## Copier-coller de pose

`Ctrl+C` copie la pose du personnage sélectionné, `Ctrl+V` la colle sur un autre, à l'image courante.
`Ctrl+Maj+V` la colle en miroir, gauche et droite inversées. Tu retrouves ces commandes dans le menu
Édition, dans l'inspecteur et au clic droit dans la liste Scène.

- **Coller l'animation** recopie toutes les clés, pas seulement l'image courante.
- **Coller la position** place le personnage au même endroit, dans la même direction, sans changer sa pose.
- Homme, femme ou robot : chacun garde la taille de ses membres.

<a id="grille-au-sol"></a>

## Grille au sol orientable

Dans **Affichage > Grille** :

- **Rotation** : glisse, tape un angle ou avance par pas de 15°. **Aligner sur le personnage sélectionné**
  fait la même chose d'un clic.
- **Placer sous le personnage sélectionné** (`G`) pose la grille à ses pieds, même sur un toit. À
  l'inverse, **Poser le personnage au centre de la grille** l'amène à elle.
- **Hauteur** l'ajuste, **Origine** la ramène au point de départ.

Le projet garde son angle et sa position.

<a id="sol-et-marche"></a>

## Sol et marche automatique

Ces réglages sont dans la fenêtre **🗺 Choisir une carte et un lieu…**

- **Personnages posés sur le sol** : un personnage que tu fais glisser se pose sur le terrain, les
  escaliers, les toits, les passerelles et les rochers. Il refuse une pente trop forte : 35° par défaut,
  réglable de 5° à 80°. Sur une pente, chaque pied trouve le sol et la jambe la plus haute se plie.
- **Marche automatique** : donne à un personnage deux positions éloignées d'au moins 30 cm, et il marche de
  l'une à l'autre, ou court au-delà de 3 m/s, sans glisser. Il regarde où il va, monte les marches, et
  s'arrête devant un mur ou une rambarde. Déplace l'arrivée, et la marche s'adapte : aucune clé n'est
  écrite. Choisis son allure selon ce qu'il porte : fusil, pistolet, lance-roquettes, lance-grenades,
  trousse de soins ou outil de construction.
- Une animation que tu as posée entre les deux positions garde la main sur la marche automatique.
- **Tracé des déplacements** (menu Affichage) : une ligne au sol montre le chemin de chaque personnage, du
  petit cercle de départ au double cercle d'arrivée. Elle n'apparaît jamais dans les photos ni les vidéos.
- **Durée du trajet** : l'étiquette à l'arrivée donne la distance, la durée et la vitesse moyenne. Au-delà
  du sprint du jeu (6,5 m/s), elle passe au rouge et propose d'arriver en marchant (2 m/s), en courant
  (4 m/s) ou en sprint : les clés suivantes sont décalées d'autant.
- **Limiter la vitesse des personnages** fait cette correction toute seule (désactivé par défaut).

<a id="timeline"></a>

## Timeline à images clés

Chaque modification pose une clé à l'image courante. Les acteurs, la caméra de prise, le soleil et
l'ambiance ont chacun leur piste.

- Clique sur un losange pour aller à sa clé, glisse-le pour la déplacer, clic droit pour la supprimer.
  `Ctrl+Z` annule.
- **Entre deux clés** : mouvement lissé, linéaire ou par palier, au choix pour les nouvelles clés.
  **Vitesse**, dans les outils 🎥 Prise, passe toutes les clés de caméra en vitesse douce ou linéaire.
- Tu peux aussi poser une clé sur toute la pose, ou lire en boucle. Avec une entrée et une sortie, la
  lecture tourne entre les deux.
- **Images par seconde** : les changer ne modifie ni la durée ni la vitesse. Une valeur plus basse peut
  fondre des clés très proches. La vidéo a sa propre cadence : 30 ips ici donnent sans problème une vidéo
  en 60 ips.

<a id="animations-du-jeu"></a>

## Animations du jeu

L'onglet **🏃 Animations du jeu** réunit environ 1 300 clips : courses, tirs, rechargements, morts,
véhicules, emotes… Cherche par nom ou filtre par catégorie.

- Un clic montre l'animation en boucle sur le personnage sélectionné.
- **⬇ Écrire dans la timeline** la transforme en clés, avec la vitesse et le nombre de répétitions voulus.
  Tu peux ensuite retoucher chaque clé.
- **📌 Garder seulement la pose affichée** n'en prend qu'une image.
- Avec **Déplacement**, le personnage avance vraiment : une course parcourt environ 4 m/s, et les
  répétitions s'enchaînent bout à bout.

<a id="melange-danimations"></a>

## Mélange d'animations

La section **Mélange** de l'onglet Animations combine une animation avec celle déjà en place :

- **Remplacer** : elle prend sa place, avec un poids de 0 à 1 et des fondus d'entrée et de sortie.
- **Superposer** : elle s'ajoute par-dessus. C'est fait pour les clips « Additive » du jeu, comme le recul
  ou la visée.
- **Partie du corps** : tout le corps, le haut ou le bas. Garde par exemple les jambes d'une course avec une
  visée au fusil en haut.

PlanetStudio choisit le mode et la partie du corps d'après le nom du clip ; tu peux les changer.

<a id="animations-fbx"></a>

## Animations FBX (Mixamo)

Importe une animation de [Mixamo](https://www.mixamo.com) : elle est transférée sur le squelette du soldat,
puis se règle comme un clip du jeu.

1. Sur Mixamo, exporte en *FBX Binary*, *Without Skin*. Pour une marche ou une course sur place, coche
   *In Place*.
2. Glisse le `.fbx` sur la fenêtre. Tu peux aussi cliquer sur un des fichiers proposés (ceux de
   Téléchargements et de `Documents/PlanetStudio`), ou coller son chemin puis **Importer**.
3. Regarde l'aperçu, règle la vitesse et le mélange, puis **⬇ Écrire dans la timeline**.

- Les squelettes Unreal, fréquents sur Sketchfab, marchent aussi. Les FBX au format texte (ASCII) ne sont
  pas lus.
- Pour les packs [Motifect](https://motifect.io), prends les fichiers du dossier `Animations`, pas ceux du
  dossier `BVH`. Leurs marches et leurs courses avancent toujours vraiment.

![Danse Mixamo transférée sur un soldat TR](anim_fbx_mixamo.png)

<a id="danses-de-groupe"></a>

## Danses de groupe

En haut de l'onglet Animations, choisis une danse : la danse du cheval, ou une animation FBX importée.

- **Danse du cheval** : règle son tempo et sa durée. Elle marche avec tous les personnages, robots NSO
  compris.
- **Faire danser** anime le personnage sélectionné, **Faire danser tous les personnages** toute la scène en
  même temps.
- **Créer une troupe** ajoute de 2 à 24 soldats de toutes les factions, en formation en V, qui dansent dès
  leur arrivée.

<a id="tirs"></a>

## Tirs

Un soldat armé tire droit devant lui avec **🔫 Tirer**, dans l'inspecteur. Pour viser un point, fais un
clic droit dessus dans la vue, puis **🔫 Tirer ici**, ou **🔫 Se tourner et tirer ici** pour qu'il lui
fasse face d'abord.

Une seule clé sur la piste **🔫 Tirs** donne tout le reste : flamme, fumée, douilles, traçantes, recul et
impact sur ce qui est touché.

- **Réglages** : clique sur la clé pour changer l'image, le nombre de coups, la cadence, la dispersion, la
  vitesse, le recul, la matière touchée et les traçantes.
- La cadence, les effets et le recul sont ceux du jeu. Le recul s'ajoute à n'importe quelle pose, et la main
  gauche reste sur l'arme. Si plusieurs rafales se chevauchent, seule la dernière fait bouger le corps.
- **Matière touchée** : elle est lue dans le décor, comme pour les [impacts](#impacts). Les trous de balles
  suivent la timeline.
- **Son** : les tirs et les impacts s'entendent pendant la lecture et dans les vidéos, depuis la caméra
  affichée, selon la distance et la direction. Le bouton **🔊**, à côté de Boucle, règle le volume de la
  lecture sans toucher aux exports.

<a id="grenades"></a>

## Grenades

Sélectionne un soldat, fais un clic droit là où la grenade doit tomber, puis **💣 Lancer une grenade ici**,
ou **💣 Se tourner et lancer ici**. Dans l'inspecteur, **💣 Lancer** la jette droit devant.

Une seule clé, sur la même piste que les tirs, donne le geste, le vol, les rebonds, l'explosion, la brûlure
au sol et les bruits.

- **Le geste** se joue par-dessus n'importe quelle pose, même en marchant : la grenade part une demi-seconde
  après la clé. Décoche **Geste du lancer** pour animer le bras toi-même : elle part alors à l'image de la
  clé.
- **La grenade** : à fragmentation par défaut. Choisis-en une autre dans la liste : fumigène, soin,
  réparation, résurrection, IEM, flash, commotion, antivéhicule, incendiaire, collante, couteaux de
  lancer… Si le soldat en a déjà une [en main](#armes-en-main), c'est elle qui part, et elle
  revient pour le lancer suivant.
- **Le vol** passe par le point cliqué, puis rebondit sur le sol, les murs, les caisses, les véhicules et
  les personnages. Un véhicule qui roule emporte la grenade arrêtée sur lui. La vue de travail montre le
  trajet en pointillés. **Cloche** règle la hauteur de l'arc, **Rebond** l'élan gardé à chaque choc.
- **Part** choisit ce qui la déclenche : la fin de la mèche, le premier choc ou l'arrêt au sol. Un nuage ou
  un champ de soin a aussi sa durée. La timeline s'allonge au besoin.
- Un MAX n'a pas de main libre : il ne lance rien.

<a id="impacts"></a>

## Impacts

Un clic droit sur un sol, un mur, un toit ou un rocher pose un impact du jeu : trous de balles, brûlures
d'explosion, entailles de couteau, traces de chenilles, neige soufflée.

- Le menu dit de quoi est faite la surface (« Surface : Métal ») et propose d'abord les impacts que le jeu y
  laisse, par taille. Beaucoup de murs qui ressemblent à du béton sont en métal pour le jeu.
- Dessous, les 70 impacts restent disponibles partout, rangés par famille. Les traces de chenilles suivent
  la direction du clic.
- **Encore** repose le dernier en l'adaptant à la surface : un trou dans le métal devient un trou dans la
  roche.
- **✖ Retirer cet impact** enlève celui sous le curseur. Le menu Décor les compte et les retire tous d'un
  coup. `Ctrl+Z` annule.

<a id="bruits-de-pas"></a>

## Bruits de pas

Dès qu'un pied touche le sol, on entend le pas du jeu, dans la vue comme dans les vidéos. Cela marche avec
toutes les animations : celles du jeu, la marche automatique, Mixamo, les danses et tes propres poses.

- Le bruit dépend de l'allure (marche, course, atterrissage) et de ce qui est sous le pied : métal, grille,
  roche, bois, terre, herbe, neige, eau peu profonde… Sans décor, c'est du métal. Les MAX ont leurs propres
  pas.
- Le menu **🔊** impose un même sol partout, règle le volume des pas ou les coupe. Ce volume vaut aussi pour
  les exports. Il est à 200 % par défaut : à 100 %, celui du jeu, une marche s'entend à peine.

<a id="deux-cameras"></a>

## Deux caméras

Comme dans Source Filmmaker :

- la **caméra de travail** 🛠 est libre, pour préparer la scène. Elle n'est jamais exportée ;
- la **caméra de prise** 🎥 fait la photo et la vidéo. Elle est fixe, et s'anime dès qu'elle a une clé.

`C` ou les boutons en haut de la vue passent de l'une à l'autre. En vue Prise, tes déplacements pilotent la
caméra de prise, et posent une clé à l'image courante si elle est animée. Le cadre affiché est exactement
celui de l'image exportée.

En vue de travail, un moniteur en haut à droite montre ce qu'elle filme : clique dessus pour y passer.
**📷 Placer la prise ici** la met à la place de ta vue.

<a id="camera-predefinie"></a>

## Caméra prédéfinie

Le bouton **🎞 Caméra prédéfinie**, en haut de la vue, crée un mouvement de caméra autour d'un personnage.

1. **Personnage filmé** : celui qui est sélectionné, ou le seul de la scène.
2. **Mouvement de la caméra** : tour à 360°, demi-tour, arc de 90°, spirale montante, travelling avant ou
   arrière, grue, plan fixe, ou caméra embarquée (POV).
3. **Réglages** :
   - **cadrage** (du gros plan au plan large), **champ de vision**, **distance**, et **hauteur**, de la
     contre-plongée à la vue du dessus ;
   - **départ** ou **côté**, dans la liste ou en degrés : 0° de face, 90° à la gauche du personnage, 180° de dos,
     -90° à sa droite ;
   - **sens**, **durée** et **vitesse** : douce, constante, par élans ou dessinée à la souris ;
   - **suivre le personnage** s'il bouge ;
   - **effacer les anciennes clés de caméra**. Sinon, le mouvement s'insère à l'image de début, avec une
     coupe avant et après.

Tant que la fenêtre est ouverte, la caméra de prise montre le résultat en direct, et **▶ Lire l'aperçu** le
joue. Rien n'est écrit avant **OK** : fermer la fenêtre rend la caméra d'avant. Après OK, les clés restent
modifiables et `Ctrl+Z` annule. **🗑 Effacer toutes les clés de caméra** la rend fixe.

### Caméra embarquée (POV)

La caméra est fixée sur le personnage et suit tous ses mouvements, même si tu changes son animation
ensuite.

- **Emplacement** : yeux, casque, épaule droite, épaule gauche ou torse. **Orientation** et **Décalage**
  ajustent l'image ; en vue Prise, le clic droit tenu oriente la caméra et les touches de vol la décalent.
- **Stabilisation** adoucit les secousses de la tête. **Inclinaison** dit combien l'image penche avec elle :
  à 0 %, l'horizon reste droit.
- Décoche **Pour toute la vidéo** pour ne l'utiliser qu'un moment : la caméra coupe vers le personnage, puis
  revient au plan d'avant.
- Sur la timeline, une barre verte montre où elle est embarquée. En vue Prise, `K` y pose une nouvelle clé :
  la caméra passe en douceur d'un réglage à l'autre. Rouvre la fenêtre pour changer l'emplacement.
- Un clic dans la vue Prise traverse le personnage qui porte la caméra, et choisit celui de derrière.

### Courbe de vitesse

Le graphique sous **Vitesse** montre la vitesse de la caméra au fil du temps. Glisse un point pour le
déplacer, clique à côté pour en ajouter un, clic droit pour l'enlever. La durée et le trajet ne changent
pas : la caméra va plus vite là où la courbe est haute, et s'arrête là où elle touche le bas.

- Pour un tour à 360° qui boucle sans à-coup, garde une vitesse constante, ou une courbe qui commence et
  finit à la même hauteur, au-dessus de zéro.
- **💾 Mes courbes** enregistre la tienne sous un nom. **📤 Partager** montre son fichier `.pscurve`, prêt à
  envoyer. Pour en ouvrir un, clique sur **📥 Importer…** ou glisse-le sur la fenêtre.

<a id="photo"></a>

## Photo

`P`, ou **Fichier > Prendre une photo**, enregistre l'image courante vue par la caméra de prise, jusqu'à
15360×8640. Le format, le nom et la taille se règlent dans l'onglet Image de la
[fenêtre Exporter](#fenetre-exporter).

<a id="post-traitement"></a>

## Post-traitement

**Affichage > 🎨 Post-traitement…** règle l'image finale. La vue, les photos et les vidéos l'utilisent, et le
projet le garde.

- **Trois ambiances toutes prêtes** : **Neutre**, **Cinéma** et **Jeu (live)**. La dernière reproduit les
  couleurs et le vignettage du jeu ; elle va avec le ciel, le brouillard et la lumière d'une carte.
- **Étalonnage** : exposition, contraste, saturation, température, teinte, et rendu des tons (aucun,
  filmique doux, ACES contrasté ou AgX).
- **Étalonnage du jeu selon l'heure** : avec le ciel d'une carte, les couleurs du jeu changent entre le jour,
  le coucher et la nuit. Il remplace le rendu des tons.
- **Objectif** : vignettage, grain de pellicule, saleté, reflets du soleil et netteté.
- **Profondeur de champ** : mise au point sur la cible de la caméra ou à une distance donnée, et force du
  flou. Le résultat est le même à toutes les tailles d'export.
- **Flou de mouvement** : à 1, celui du jeu à 60 images par seconde. Un sujet que la caméra suit reste net.
  Dans la vue de travail, seuls les acteurs animés sont flous.

![Indar : studio avant, studio « Jeu (live) » (version 0.4, avec l'ancien Reinhard), jeu](comparaison_indar_live.jpg)

<a id="fenetre-exporter"></a>

## Fenêtre Exporter

Ouvre-la avec **🎬 Exporter**, en haut de la vue, ou dans le menu Fichier. Les réglages sont à gauche,
l'aperçu de la caméra de prise à droite. Elle retient tes réglages d'une fois à l'autre.

### Format de prise de vue

Il se règle ici ou avec le bouton `▭ 1920×1080` de la barre 🎥 Prise. Il fixe le cadre de la vue Prise et les
proportions de toutes tes images : 720p, 1080p, 1440p, 4K,
ultra-large 21:9, cinéma 2,39:1, vertical 9:16, carré, portrait 4:5, photo 3:2, A4 ou personnalisé. Vidéos
et photos en sont un multiple, de ×0,5 à ×4, ou une largeur libre. En 1080p, une vidéo ×1 et une photo ×2 en
4K ont donc le même cadrage.

### Vidéo

| Format | Taille maximale | À savoir |
|---|---|---|
| H.264 (MP4) | 4K | Se lit partout |
| HEVC / H.265 (MP4) | 8K | Plus léger, demande ffmpeg |
| AV1 (MP4) | 8K | Plus léger, sans rien installer |
| GIF animé | | Sans son |
| Séquence d'images | | PNG, JPEG, TIFF, WebP, BMP ou TGA, avec le son dans un `.wav` |

- **Images par seconde** : celles du projet, ou de 10 à 120. La durée ne change pas.
- **Débit** (H.264 et HEVC) : CBR, VBR en 1 ou 2 passes, ou CRF, avec un débit cible et un maximum.
- **Plage** : toute la timeline, entre l'entrée et la sortie, ou personnalisée.
- **Son** des tirs et des pas : inclus par défaut, à décocher dans les options.
- Si le fichier existe déjà, une fenêtre propose d'ajouter un numéro, de changer de nom ou de l'écraser.

### Image

L'image courante, en PNG, JPEG, TIFF, WebP, BMP ou TGA, deux fois plus grande que le format de prise par
défaut. Les fichiers se numérotent tout seuls.

### Travailler pendant un export

La vidéo s'exporte en arrière-plan, telle qu'était ta scène au clic sur Exporter. Continue à modifier, ou
ouvre un autre projet : elle ne change pas. La vue est un peu moins fluide, et la carte graphique a besoin de
mémoire pour une seconde copie de la scène.

- L'avancement s'affiche dans la barre d'état et sur l'icône de la barre des tâches. Elle passe au rouge si
  un export a échoué en ton absence.
- Clique sur la barre d'état pour arrêter un export : la vidéo garde les images déjà rendues. En VBR 2
  passes, **Abandonner** l'arrête aussitôt, sans vidéo.
- **File d'attente** met une vidéo de côté, **Exporter à la suite** la lance dès que la précédente est finie.
  La file peut mélanger projets et cartes, mais elle est perdue si tu fermes PlanetStudio.

<a id="materiaux-du-jeu"></a>

## Matériaux du jeu

Relief, brillance et zones lumineuses viennent des textures du jeu.

- **Lumières** : les LED, les emblèmes et les voyants des armes brillent avec un halo. Ceux des bases
  faiblissent en plein jour et ressortent à l'aube et la nuit.
- **Auraxium** : métal liquide, avec des flammes aux couleurs de la faction sur les bords, qui ondulent avec
  la timeline. Les armes et les garnitures de véhicules Auraxium l'ont aussi.
- **Chenilles des chars** : elles défilent quand le véhicule avance ou recule entre deux clés, sans patiner.
- **Biolab enneigé** : les Biolabs s'affichent sans leur décoration de fin d'année. Pour la remettre, clic
  droit sur le Biolab lui-même, puis **❄ Biolab enneigé (Auraximas)**.

Le relief et les lumières se coupent dans la fenêtre [Qualité graphique](#qualite-graphique).

<a id="qualite-graphique"></a>

## Qualité graphique

**Affichage > ⚙ Qualité graphique…** propose trois préréglages : **Aperçu**, le plus rapide, **Équilibré**, par
défaut, et **Rendu final**. Photos et vidéos utilisent toujours Rendu final, sauf si tu décoches la case.
Elles sont aussi rendues 2, 3 ou 4 fois plus grandes, puis réduites, pour des bords plus nets.

Ce que change chaque réglage :

- **Anticrénelage** : MSAA et FXAA lissent les bords, **Reflets lissés** évite que le soleil scintille sur
  les petits reliefs et l'eau.
- **Résolution de la vue** : de 50 à 200 %. C'est le premier réglage à baisser si la vue rame.
- **Ombres** : de désactivées à ultra, de plus en plus précises.
- **Textures** : pleine taille, 1/2, 1/4 ou 1/8. Le filtrage bicubique et la netteté améliorent les gros
  plans.
- **Bloom** : halo autour des zones très lumineuses. Mets 0 si tu joues sans.
- **Occlusion ambiante** : assombrit les creux, comme les plis ou le pied des herbes.
- **Reflets d'écran** : les sols et les métaux lisses reflètent ce qui est visible à l'image.
- **Particules**, **terrain**, **flore** et **eau** : leur quantité, leur distance et leur finesse. En basse
  qualité, l'eau a des rides fixes.

Ces réglages sont ceux de ton PC : ils ne sont pas enregistrés dans le projet.

<a id="soleil"></a>

## Soleil

Dans le menu **Affichage**, règle la direction du soleil, sa hauteur, sa couleur et sa force, ou choisis
Studio, Midi, Matin, Coucher ou Nuit. Un disque montre sa direction dans la vue de travail, jamais dans les
exports.

**🔑 Clé de soleil** l'anime. Dès qu'il a une clé, chaque réglage en pose une à l'image courante, sur la piste
**☀ Soleil** de la timeline.

<a id="ombres"></a>

## Ombres

Le soleil projette l'ombre des personnages sur eux-mêmes, entre eux et sur le sol. Dans le menu
**Affichage** :

- **Ombre au sol** règle sa force, y compris sur le sol d'un décor.
- **Le décor ombre les personnages** : sous des arbres ou derrière un bâtiment, ils passent à l'ombre.
  Décoche-le pour les garder au soleil, comme au cinéma : le sol et le décor restent ombrés.

<a id="ambiances"></a>

## Ambiances

**Affichage > Ambiance** choisit d'où viennent la lumière ambiante et les reflets : le studio gris, Indar
(canyons ou savane), Amerish, Esamir, Nexus, un ciel bleu ou l'extérieur par défaut du jeu. Règle son
orientation et son intensité : baisse-la pour une scène de nuit.

La couleur de fond se règle au même endroit ; **↺** revient au gris d'origine. **🔑 Clé d'ambiance** anime
l'orientation, l'intensité et le fond, mais pas le choix de l'ambiance.

<a id="decor-des-cartes"></a>

## Décor des cartes

**Décor > 🗺 Choisir une carte et un lieu…** charge un morceau de carte autour de tes personnages : terrain,
bâtiments, rochers, végétation, lampes et effets.

### Choisir un lieu

- Choisis Indar, Amerish, Esamir, Hossin, la VR ou le tutoriel. Avec le dossier du **jeu actuel**, ce sont
  les cartes d'aujourd'hui, avec Oshur, Nexus, le Sanctuaire et Outfit Wars en plus ; **Carte de 2019**
  revient à l'ancienne.
- Clique sur la carte : les bases y sont en orangé, et la molette zoome. Le lieu devient le centre de ta
  scène.
- **Rayon** : de 30 m à 6 km. Au-delà de 1 km, le chargement est plus long et prend plus de mémoire. Le
  terrain continue de toute façon jusqu'à l'horizon.
- **Végétation** et **Terrain** se décochent.
- **Hauteur du sol automatique** pose tes personnages au sol. Décoche-la pour les mettre sur un toit ou une
  plateforme : le décor monte et descend en direct.

Le décor se masque ou se retire depuis le menu Décor, et le projet le garde.

### Ciel et heure

- **Ciel de la carte** affiche le ciel du continent, et son curseur va de l'aube à la nuit : soleil ou lune,
  planètes, étoiles, nuages, et l'aurore d'Esamir avec le jeu actuel. Les nuages défilent avec la timeline
  et font de l'ombre au sol.
- **Le soleil suit l'heure** (coché par défaut) : direction, couleur et force du soleil vont avec le ciel.
  Décoche-le pour régler le [soleil](#soleil) à la main.
- Les boutons Matin, Midi, Coucher et Nuit du soleil mettent alors le ciel à 7 h, 13 h, 20 h et 0 h.
- **Lumière ambiante du ciel** éclaire la scène avec ce ciel, à la place de l'[ambiance](#ambiances) choisie.

![Ciel d'Esamir à 7 h, 13 h et 23 h](ciel_esamir.png) ![Ciel d'Indar à 7 h, 13 h et 23 h](ciel_indar.png)

### Brouillard et rayons du soleil

- **Brouillard** : celui de la carte, plus dense près du sol et teinté par le ciel. Le curseur le renforce ou
  l'allège.
- **Rayons du soleil** : les arbres, les bâtiments et les personnages découpent la brume éclairée. À 1×,
  c'est le rendu du jeu.
- **Nuages, brume et sol** : quantité et clarté des nuages, couleurs du terrain. À 1×, c'est le jeu.
- Sur Indar, **Ambiance d'Indar personnelle** donne une image plus chaude, une brume plus dense et de gros
  nuages. **Comme le jeu** l'enlève.

### Eau

L'eau est transparente, reflète le ciel, et ses vagues suivent la timeline. Les marais d'Hossin et d'Amerish
ont leurs algues, leur écume et leurs ronds dans l'eau.

![Marais d'Hossin](eau_hossin.png)

Un personnage qui marche dans l'eau, jusqu'à 1,6 m de fond, laisse de l'écume, des ronds et un sillage quand
il court. Il écarte les algues, qui se referment en une dizaine de secondes, et sa tenue est mouillée sous
la ligne d'eau.

![Soldat qui court dans le marais d'Hossin](sillage_hossin.png)

### Lampes, effets et vent

- **Lampes du décor** : lampes, néons et projecteurs éclairent le sol, les murs et les personnages, surtout
  la nuit. Règle leur force avec le curseur.
- **Effets du décor** : ascenseurs gravitationnels, hologrammes, geysers, cascades, fumées, étincelles,
  insectes… Les boucliers et les écrans du décor sont animés aussi.
- **Plantes dans le vent** : arbres, buissons et herbes se balancent. **Vent** et **Direction du vent**, dans
  le menu Particules, les règlent même sans particules ; à 0, tout est immobile.
- **Ombres du décor sur** règle la zone où les ombres du décor sont précises. Plus loin, elles sont plus
  floues.

Tout suit la timeline : la lecture, les photos et les vidéos montrent la même chose.

### Particules d'ambiance

**Décor > Particules** ajoute des feuilles sur Hossin, du vent de sable sur Indar, de la neige sur Esamir ou
des papillons lumineux sur Amerish. **Auto** suit la carte ; tu peux aussi choisir un effet, même sans décor.
Règle leur densité, leur taille et le vent.

Il neige aussi sous les toits : choisis **Aucune** pour une scène d'intérieur.

![Feuilles sur Hossin](particules_hossin.png) ![Vent de sable sur Indar](particules_indar.png)
![Neige sur Esamir](particules_esamir.png)

![La Couronne, Indar](decor_crown.png) ![Dans une base d'Indar](decor_base.png)
![Hossin jusqu'à l'horizon](decor_hossin.png) ![Vue d'ensemble d'Indar](carte_indar.png)

<a id="annuler-retablir"></a>

## Annuler / rétablir

`Ctrl+Z` annule, `Ctrl+Y` rétablit, `Ctrl+S` enregistre. Les projets sont des fichiers `.psproj`, dans
`Documents/PlanetStudio`. Ils s'enregistrent aussi tout seuls, toutes les 2 minutes et à la fermeture : cela
se règle dans le menu Fichier.

<a id="premier-lancement"></a>

## Premier lancement et mises à jour

Au premier lancement, indique le dossier de PlanetSide 2 avec **Parcourir…** PlanetStudio ne le cherche
jamais tout seul, et n'y écrit rien. Pour en changer : **Fichier > Changer de dossier de jeu…**

- **Avec le jeu actuel seul** : choisis son dossier, c'est tout.
- **Avec la version 2019 en plus** : ajoute-la sous **Version 2019 (facultatif)**, puis clique sur **Ouvrir**. Tu
  as alors les cartes d'aujourd'hui, avec les personnages et les animations de 2019.

Tout est expliqué dans [Fichiers du jeu](../README.fr.md#fichiers-du-jeu), y compris pour la version 0.13.0 et
les précédentes, dont la fenêtre était différente. La première ouverture est un peu
plus longue, le temps d'indexer les fichiers.

**Langue** : français ou anglais, dans le menu **🌐 Langue / Language**. Au départ, c'est celle de Windows.

**Mises à jour** : au démarrage, PlanetStudio regarde sur GitHub s'il existe une
[version plus récente](https://github.com/WowiLoveSchwepps/PlanetStudio/releases). Rien ne s'installe sans
ton accord : une fenêtre présente les nouveautés, avec **Mettre à jour** ou **Rester**. Coche **Ne plus me
proposer cette version** pour ne plus la revoir. **Aide > Rechercher des mises à jour** la rouvre, et
**Aide > Vérifier au démarrage** coupe la vérification.

<a id="raccourcis"></a>

## Raccourcis et caméra de vol

Le menu **Aide** ouvre une fenêtre à trois onglets : *Prise en main*, *Souris et caméras* et *Raccourcis*.
Dans le dernier, clique sur une touche puis appuie sur la nouvelle. `Échap` annule, un clic droit efface.
Chaque action accepte deux touches.

La caméra se pilote comme celle d'un observateur : tiens le clic droit pour regarder, et vole avec `Z`, `Q`,
`S` et `D` dans la direction du regard. Le menu 🚁, en haut de la vue, règle la vitesse, la sensibilité de la
souris, l'inertie et l'inversion verticale.

<a id="limites"></a>

## Limites actuelles et pistes

**Personnages**

- Un casque NC de la liste (`Helmet_NC_Male_All_Look013`) affiche une erreur : son modèle manque dans les
  fichiers du jeu. Le lance-roquettes Auraxium s'affiche comme une arme ordinaire.
- Les camouflages ne s'appliquent pas aux véhicules. Un changement de camouflage ou de décalcomanie ne
  s'annule pas avec `Ctrl+Z`, et une décalcomanie ne se déplace pas.
- Certains véhicules sont en plusieurs morceaux (châssis, tourelle…) à ajouter et à attacher séparément.

**Tirs, grenades et sons**

- **Se tourner et tirer ici** ne tourne le soldat que sur lui-même : pour une cible en hauteur ou à ses
  pieds, retouche la pose.
- L'eau n'arrête pas une grenade, et l'explosion ne pousse personne.
- Seuls les tirs, les impacts, les grenades et les pas s'entendent : ni véhicules, ni ambiance, ni moteurs des
  MAX. Aucun obstacle n'étouffe le son.
- Le bruit d'une arme est déduit de sa famille et de sa cadence : ce peut être celui d'une arme voisine.
- Un personnage qui flotte au-dessus du sol, ou s'y enfonce, n'a pas de bruits de pas.

**Image et décor**

- Il n'y a qu'un soleil. Sans décor, le fond est une couleur unie et l'ombre suppose un sol plat.
- L'eau ne reflète que le ciel, pas les objets ni le terrain.
- Les effets du décor ne jouent que sur les objets de la carte, pas sur ceux que tu ajoutes.

Le détail technique de ces limites est dans la
[documentation technique](technical.fr.md#détails-des-fonctionnalités).
