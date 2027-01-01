# Nouveautés des versions

Traduction de [CHANGELOG.md](CHANGELOG.md), affichée par la fenêtre de mise à jour quand PlanetStudio
est en français. Les deux fichiers ont les mêmes versions, les mêmes rubriques et autant de lignes
dans chacune : un test le vérifie. Le sens des lignes, lui, reste à relire.

À la publication, « Non publié » devient le numéro de version (`## 0.12.0`), ici comme dans
`CHANGELOG.md`.

## Non publié

### Nouveautés

- Dossier du jeu : la fenêtre est plus simple : choisis le dossier de ton PlanetSide 2 et c'est prêt, la version 2019 n'est plus qu'une option

### Corrections

- Décor : avec le jeu actuel seul, certaines cartes (Hossin, Amerish…) avaient un mauvais ciel et une mauvaise lumière, sauf en indiquant son dossier deux fois ; une seule fois suffit maintenant

## 0.13.0

### Nouveautés

- Export : les vidéos s'exportent en arrière-plan ; continue à modifier ou ouvre un autre projet, la vidéo garde ce que tu as exporté
- Export : la file d'attente peut mélanger projets et cartes, et accepte de nouvelles vidéos pendant un export
- Export : l'avancement s'affiche aussi sur l'icône de l'application, dans la barre des tâches de Windows, même fenêtre réduite ; une fois les exports finis, il passe au rouge si l'un d'eux a échoué en ton absence
- Caméra prédéfinie : nouvelle caméra embarquée (POV) : filme depuis les yeux, le casque, l'épaule ou le torse d'un personnage ; elle suit tous ses mouvements, même si tu changes l'animation ensuite
- Caméra prédéfinie : le côté se règle aussi en degrés, à côté de la liste (face, dos, profil…)
- Caméra prédéfinie : dessine la vitesse de la caméra au fil du temps sur un graphique, point par point, ou choisis la nouvelle vitesse « par élans »
- Caméra prédéfinie : enregistre tes courbes de vitesse sous un nom et partage-les par fichier ; ouvre celle qu'on t'envoie avec « Importer » ou en la glissant sur la fenêtre
- Personnages : clic droit sur un personnage pour lui mettre en main une arme ou un outil du jeu, en joue ou baissé : fusils, lance-roquettes, couteaux, grenades, outils de médecin, d'ingénieur et de reconnaissance, bras de MAX…
- Grenades : clic droit là où un soldat doit lancer une grenade ; le geste, le vol, les rebonds, l'explosion, la brûlure au sol et les bruits découlent d'une seule clé de la timeline (à fragmentation, fumigène, de soin, IEM, flash, collante, couteaux de lancer…)
- Impacts : le clic droit sur une surface affiche sa matière (métal, roche, terre, neige…) et propose les impacts que le jeu y laisse, dans toutes les tailles
- Impacts : « Encore » s'adapte à la surface : un trou de balle dans le métal devient un trou dans la roche sur un rocher, de la taille la plus proche

### Corrections

- Lecture : un personnage qui marche longtemps dans un décor ne ralentit plus la vue ni les exports
- Export : les chenilles des chars tournent maintenant dans les vidéos exportées
- Tirs : une balle qui touche le décor laisse l'impact, l'effet et le bruit de ce qu'elle touche (roche, bois, verre, chaque type de sol), et plus toujours ceux du métal ou du sol habituel de la carte
- Tirs : certains habillages d'armes qui ne pouvaient pas tirer tirent maintenant (NS-11A et Decimator « Heatwave », Decimator « Jackpot », PS1-AV Suppressor…)
- Tirs : un personnage qui marche tout seul a maintenant du recul quand il tire
- Tirs : raccourcir la timeline ne déplace plus le tir sélectionné
- Tirs : les traînées de fumée des explosions sont éclairées par le soleil comme dans le jeu, au lieu de briller en blanc
- Pas : chaque pas a le bruit de ce qui est sous le pied (métal, grille, roche, bois, chaque type de sol), et plus celui du métal sur tous les objets et du sol habituel de la carte partout ailleurs
- Biolabs : la case « Biolab enneigé » ne s'affiche que pour un clic droit sur le Biolab lui-même, plus sur le terrain autour
- Menu du clic droit : il ne se referme plus aussitôt après un clic rapide dans un décor lourd
- Impacts : annuler pendant que le menu du clic droit d'un impact est ouvert ne fait plus planter l'application

## 0.12.0

### Nouveautés

- Mises à jour : une fenêtre présente les nouveautés et les corrections avant de te laisser choisir
- Caméra : le réglage « Vitesse » passe toutes les clés déjà posées en vitesse douce ou linéaire
- Export : vidéo HEVC (H.265), encodée par ffmpeg sur carte NVIDIA, AMD, Intel ou sur le processeur : fichiers plus légers qu'en H.264, jusqu'en 8K
- Export : le rendu des vidéos et des photos est bien plus rapide, souvent de 2 à 6 fois, avec le même aspect
- Export : une fenêtre prévient avant de remplacer une vidéo qui existe déjà
- Export : le temps restant diminue pendant l'export
- Biolabs : un clic droit sur l'un d'eux remet sa décoration d'Auraximas

### Corrections

- Terrain : les entrées et les puits des bases sont ouverts, comme dans le jeu
- Biolabs : la neige et l'or des fêtes ne s'affichent plus par défaut, et le dôme est en métal simple sur toutes les cartes
- Timeline : changer la cadence garde la vitesse de l'animation
- Timeline : les repères d'entrée et de sortie, les clés et les poignées de zoom s'attrapent mieux
- Personnages : viser l'arête biseautée d'un objet les pose maintenant dessus
