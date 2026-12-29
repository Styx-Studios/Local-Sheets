//! French translations for the interface strings in i18n.rs.

/// Returns the French translation for `text`, or `None` so callers fall back to English.
pub(super) fn translate(text: &str) -> Option<&'static str> {
    Some(match text {
        "Different First Page" => "Première page différente",
        "Different Odd & Even Pages" => "Pages paires et impaires différentes",
        "Scale with Document" => "Mettre à l'échelle avec le document",
        "Align with Page Margins" => "Aligner sur les marges de la page",
        "Paste" => "Coller",
        "Paste Values" => "Coller les valeurs",
        "Paste Formulas" => "Coller les formules",
        "Paste Formatting" => "Coller la mise en forme",
        "Transpose" => "Transposer",
        "Paste Link" => "Coller la liaison",
        "Paste Special…" => "Collage spécial…",
        "Insert Copied Cells" => "Insérer les cellules copiées",
        "Insert Copied Cells…" => "Insérer les cellules copiées…",
        "Insert Cut Cells" => "Insérer les cellules coupées",
        "Insert Paste" => "Insérer en collant",
        "Cut" => "Couper",
        "Copy" => "Copier",
        "Format Painter (double-click to keep it on)" => "Reproduire la mise en forme (double-clic pour la conserver)",
        "Bold" => "Gras",
        "Italic" => "Italique",
        "Double Underline" => "Double soulignement",
        "Strikethrough" => "Barré",
        "Underline" => "Souligné",
        "Increase Font Size" => "Augmenter la taille de police",
        "Decrease Font Size" => "Réduire la taille de police",
        "Wrap Text" => "Renvoyer à la ligne automatiquement",
        "Merge & Center" => "Fusionner et centrer",
        "Merge Cells" => "Fusionner les cellules",
        "Merge Across" => "Fusionner horizontalement",
        "Unmerge Cells" => "Annuler la fusion des cellules",
        "Fill Color" => "Couleur de remplissage",
        "Font Color" => "Couleur de police",
        "Borders" => "Bordures",
        "Top\nAlign" => "Aligner en\nhaut",
        "Middle\nAlign" => "Aligner au\nmilieu",
        "Bottom\nAlign" => "Aligner en\nbas",
        "Left" => "Gauche",
        "Right" => "Droite",
        "Center" => "Centré",
        "Horizontal" => "Horizontal",
        "Vertical Text" => "Texte vertical",
        "Decrease Indent" => "Diminuer le retrait",
        "Increase Indent" => "Augmenter le retrait",
        "Orientation" => "Orientation",
        "Page Layout|Orientation" => "Orientation",
        "Angle Counterclockwise" => "Inclinaison vers la gauche",
        "Angle Clockwise" => "Inclinaison vers la droite",
        "Rotate Text Up" => "Pivoter le texte vers le haut",
        "Rotate Text Down" => "Pivoter le texte vers le bas",
        "Accounting Number Format" => "Format de nombre Comptabilité",
        "Percent Style" => "Style de pourcentage",
        "Comma Style" => "Style de milliers",
        "Increase Decimal" => "Ajouter une décimale",
        "Decrease Decimal" => "Retirer une décimale",
        "More Accounting Formats…" => "Autres formats comptables…",
        "Conditional\nFormatting" => "Mise en forme\nconditionnelle",
        "Conditional Formatting" => "Mise en forme conditionnelle",
        "Format\nas Table" => "Mettre sous forme\nde tableau",
        "Cell\nStyles" => "Styles de\ncellules",
        "Format Cells…" => "Format de cellules…",
        "Format Cell Alignment…" => "Format d'alignement de cellule…",
        "Format\nPane" => "Volet\nFormat",
        "Format" => "Format",
        "Insert" => "Insertion",
        "Insert Cells…" => "Insérer des cellules…",
        "Delete" => "Supprimer",
        "Delete Cells…" => "Supprimer des cellules…",
        "Insert Sheet Rows" => "Insérer des lignes de feuille",
        "Insert Sheet Columns" => "Insérer des colonnes de feuille",
        "Delete Sheet Rows" => "Supprimer des lignes de feuille",
        "Delete Sheet Columns" => "Supprimer des colonnes de feuille",
        "Row Height…" => "Hauteur de ligne…",
        "AutoFit Row Height" => "Ajustement automatique de la hauteur de ligne",
        "Column Width…" => "Largeur de colonne…",
        "AutoFit Column Width" => "Ajustement automatique de la largeur de colonne",
        "Default Width…" => "Largeur par défaut…",
        "Hide Rows" => "Masquer les lignes",
        "Unhide Rows" => "Afficher les lignes",
        "Hide Columns" => "Masquer les colonnes",
        "Unhide Columns" => "Afficher les colonnes",
        "Lock Cell" => "Verrouiller la cellule",
        "Clear" => "Effacer",
        "Clear All" => "Effacer tout",
        "Clear Formats" => "Effacer les formats",
        "Clear Contents" => "Effacer le contenu",
        "Clear Comments and Notes" => "Effacer les commentaires et les notes",
        "Clear Hyperlinks" => "Effacer les liens hypertexte",
        "AutoSum" => "Somme automatique",
        "Flash\nFill" => "Remplissage\ninstantané",
        "Flash Fill" => "Remplissage instantané",
        "Fill" => "Remplir",
        "Clear Print Area" => "Effacer la zone d'impression",
        "Find &\nSelect" => "Rechercher et\nsélectionner",
        "Find…" => "Rechercher…",
        "Replace…" => "Remplacer…",
        "Go To…" => "Atteindre…",
        "Go To Special…" => "Atteindre spécial…",
        "PivotTable" => "Tableau croisé dynamique",
        "Recommended\nCharts" => "Graphiques\nrecommandés",
        "Table" => "Tableau",
        "Pictures" => "Images",
        "Shapes" => "Formes",
        "Icons" => "Icônes",
        "Text\nBox" => "Zone de\ntexte",
        "Comment" => "Commentaire",
        "New\nComment" => "Nouveau\ncommentaire",
        "New Note" => "Nouvelle note",
        "Show/Hide Note" => "Afficher/masquer la note",
        "Header &\nFooter" => "En-tête et\npied de page",
        "Text to\nColumns" => "Convertir le texte\nen colonnes",
        "Link" => "Lien",
        "Symbol" => "Symbole",
        "Equation" => "Équation",
        "Insert New Equation..." => "Insérer une nouvelle équation",
        "Sparklines" => "Courbes de tendance",
        "Checkbox" => "Case à cocher",
        "Insert checkboxes in the selected cells" => "Insérer des cases à cocher dans les cellules sélectionnées",
        "Header & Footer" => "En-tête et pied de page",
        "Draw with ink" => "Dessiner à l'encre",
        "Eraser" => "Gomme",
        "Ink to\nShape" => "Encre en\nforme",
        "Select\nObjects" => "Sélectionner les\nobjets",
        "Themes" => "Thèmes",
        "Margins" => "Marges",
        "Left Margin" => "Marge gauche",
        "Right Margin" => "Marge droite",
        "Top Margin" => "Marge haute",
        "Bottom Margin" => "Marge basse",
        "Header Margin" => "Marge de l'en-tête",
        "Footer Margin" => "Marge du pied de page",
        "Size" => "Taille",
        "Print\nArea" => "Zone\nd'impression",
        "Set Print Area" => "Définir la zone d'impression",
        "Breaks" => "Sauts",
        "Insert Page Break" => "Insérer un saut de page",
        "Remove Page Break" => "Supprimer le saut de page",
        "Reset All Page Breaks" => "Réinitialiser tous les sauts de page",
        "Print\nTitles" => "Titres à\nimprimer",
        "Sheet\nRight-to-Left" => "Feuille de\ndroite à gauche",
        "Sheet Right-to-Left" => "Feuille de droite à gauche",
        "Narrow" => "Étroit",
        "Wide" => "Large",
        "Normal" => "Normal",
        "Portrait" => "Portrait",
        "Landscape" => "Paysage",
        "Custom Margins…" => "Marges personnalisées…",
        "Insert\nFunction" => "Insérer une\nfonction",
        "Name\nManager" => "Gestionnaire\nde noms",
        "Define Name" => "Définir un nom",
        "Use in Formula" => "Utiliser dans la formule",
        "Create from Selection" => "Créer à partir de la sélection",
        "Trace Precedents" => "Repérer les antécédents",
        "Trace Dependents" => "Repérer les dépendants",
        "Remove Arrows" => "Supprimer les flèches",
        "Show Formulas" => "Afficher les formules",
        "Error Checking" => "Vérification des erreurs",
        "Trace Error" => "Repérer une erreur",
        "Circular References" => "Références circulaires",
        "Python Mode" => "Mode Python",
        "Evaluate Formula" => "Évaluation de formule",
        "Watch Window" => "Fenêtre Espion",
        "Calculation\nOptions" => "Options de\ncalcul",
        "Calculate Now" => "Calculer maintenant",
        "Calculate Sheet" => "Calculer la feuille",
        "Automatic" => "Automatique",
        "Automatic Except for Data Tables" => "Automatique sauf pour les tables de données",
        "Manual" => "Manuel",
        "Sort &\nFilter" => "Trier et\nfiltrer",
        "Sort" => "Trier",
        "Sort A to Z" => "Trier de A à Z",
        "Sort Z to A" => "Trier de Z à A",
        "Custom Sort…" => "Tri personnalisé…",
        "Filter" => "Filtrer",
        "Reapply" => "Réappliquer",
        "Get Data\n(Text/CSV)" => "Obtenir des données\n(Texte/CSV)",
        "Remove\nDuplicates" => "Supprimer les\ndoublons",
        "Data\nValidation" => "Validation des\ndonnées",
        "Data Validation" => "Validation des données",
        "Data Validation…" => "Validation des données…",
        "Circle Invalid Data" => "Cerner les données non valides",
        "Clear Validation" => "Effacer la validation",
        "Group" => "Grouper",
        "Ungroup" => "Dissocier",
        "Show Detail" => "Afficher le détail",
        "Hide Detail" => "Masquer le détail",
        "Subtotal" => "Sous-total",
        "Data\nAnalysis" => "Analyse de\ndonnées",
        "Data Analysis" => "Analyse de données",
        "Solver" => "Solveur",
        "What-If\nAnalysis" => "Analyse\nde scénarios",
        "Data Table…" => "Table de données…",
        "Scenario Manager…" => "Gestionnaire de scénarios…",
        "Goal Seek…" => "Valeur cible…",
        "Forecast\nSheet" => "Feuille de\nprévision",
        "Spelling" => "Orthographe",
        "Check\nAccessibility" => "Vérifier\nl'accessibilité",
        "Threaded Comments" => "Commentaires en fil de discussion",
        "Show\nComments" => "Afficher les\ncommentaires",
        "Previous" => "Précédent",
        "Next" => "Suivant",
        "Previous Comment" => "Commentaire précédent",
        "Next Comment" => "Commentaire suivant",
        "Show All Notes" => "Afficher toutes les notes",
        "Convert to Comments" => "Convertir en commentaires",
        "Protect\nWorkbook" => "Protéger le\nclasseur",
        "Allow Edit\nRanges" => "Autoriser la modification\ndes plages",
        "Allow Edit Ranges" => "Autoriser la modification des plages",
        "Unprotect\nSheet" => "Ôter la protection\nde la feuille",
        "Protect Sheet…" => "Protéger la feuille…",
        "Unprotect Sheet…" => "Ôter la protection de la feuille…",
        "Comments" => "Commentaires",
        "Notes" => "Notes",
        "Page Break\nPreview" => "Aperçu des sauts\nde page",
        "Page\nLayout" => "Mise en\npage",
        "Formula Bar" => "Barre de formule",
        "Name Box" => "Zone de nom",
        "Cell Editor" => "Éditeur de cellule",
        "Font Size" => "Taille de police",
        "Gridlines" => "Quadrillage",
        "Headings" => "En-têtes",
        "Zoom" => "Zoom",
        "Magnification" => "Zoom",
        "Fit selection" => "Ajuster la sélection",
        "100%" => "100 %",
        "Zoom to\nSelection" => "Zoom sur la\nsélection",
        "Freeze\nPanes" => "Figer les\nvolets",
        "Freeze Panes" => "Figer les volets",
        "Freeze Top Row" => "Figer la ligne supérieure",
        "Freeze First Column" => "Figer la première colonne",
        "Unfreeze Panes" => "Libérer les volets",
        "Dark Mode" => "Mode sombre",
        "Display theme" => "Thème d'affichage",
        "Animations" => "Animations",
        "Glide the selection outline to the cell you move to instead of jumping there" => {
            "Faire glisser le contour de la sélection jusqu'à la cellule de destination au lieu d'y sauter directement"
        }
        "System" => "Système",
        "Light" => "Clair",
        "Dark" => "Sombre",
        "Interface language" => "Langue de l'interface",
        "Interface size" => "Taille de l'interface",
        "Auto" => "Automatique",
        "Drag to freeze columns" => "Faites glisser pour figer les colonnes",
        "Drag to freeze rows" => "Faites glisser pour figer les lignes",
        "Command\nPalette" => "Palette de\ncommandes",
        "Agent\nControl" => "Contrôle de\nl'agent",
        "Action\nJournal" => "Journal des\nactions",
        "About\nLocal Sheets" => "À propos de\nLocal Sheets",
        "Share" => "Partager",
        "Add Chart\nElement" => "Ajouter un élément\nde graphique",
        "Change\nChart Type" => "Modifier le type\nde graphique",
        "Switch\nRow/Column" => "Permuter\nligne/colonne",
        "Select\nData" => "Sélectionner les\ndonnées",
        "Data Labels: None" => "Étiquettes de données : Aucune",
        "Data Labels: Show" => "Étiquettes de données : Afficher",
        "Legend: None" => "Légende : Aucune",
        "Legend: Bottom" => "Légende : Bas",
        "Legend: Top" => "Légende : Haut",
        "Legend: Right" => "Légende : Droite",
        "Gridlines: None" => "Quadrillage : Aucun",
        "Gridlines: Show" => "Quadrillage : Afficher",
        "Chart\nTitle" => "Titre du\ngraphique",
        "Delete\nChart" => "Supprimer le\ngraphique",
        "Convert\nto Range" => "Convertir\nen plage",
        "Table\nStyles" => "Styles de\ntableau",
        "Top 10 Items" => "10 premiers éléments",
        "Top 10%" => "10 % les plus élevés",
        "Bottom 10 Items" => "10 derniers éléments",
        "Bottom 10%" => "10 % les moins élevés",
        "Above Average" => "Au-dessus de la moyenne",
        "Below Average" => "En dessous de la moyenne",
        "Clear Rules from Entire Sheet" => "Effacer les règles de la feuille entière",
        "Clear Rules from Selected Cells" => "Effacer les règles des cellules sélectionnées",
        "Constants" => "Constantes",
        "Data Bars" => "Barres de données",
        "Color Scales" => "Échelles de couleurs",
        "Icon Sets" => "Jeux d'icônes",
        "Home" => "Accueil",
        "Draw" => "Dessin",
        "Page Layout" => "Mise en page",
        "Formulas" => "Formules",
        "Data" => "Données",
        "Review" => "Révision",
        "View" => "Affichage",
        "Automate" => "Automatiser",
        "Help" => "Aide",
        "Table Design" => "Création de tableau",
        "Chart Design" => "Création de graphique",
        "Ready" => "Prêt",
        "Enter" => "Entrée",
        "Edit" => "Modifier",
        "Point" => "Point",
        "Calculate" => "Calculer",
        "Select destination and press Enter or choose Paste" => "Sélectionnez la destination et appuyez sur Entrée ou choisissez Coller",
        "General" => "Standard",
        "Number" => "Nombre",
        "Currency" => "Monétaire",
        "Accounting" => "Comptabilité",
        "Date" => "Date",
        "Time" => "Heure",
        "Percentage" => "Pourcentage",
        "Fraction" => "Fraction",
        "Scientific" => "Scientifique",
        "Text" => "Texte",
        "Special" => "Spécial",
        "Custom" => "Personnalisée",
        "Short Date" => "Date courte",
        "Long Date" => "Date longue",
        "More Number Formats…" => "Autres formats numériques…",
        "Financial" => "Financières",
        "Recently Used" => "Récemment utilisées",
        "Logical" => "Logiques",
        "Date & Time" => "Date et heure",
        "Lookup & Reference" => "Recherche et référence",
        "Math & Trig" => "Maths et trigonométrie",
        "More Functions" => "Autres fonctions",
        "Sheet Options|View" => "Affichage",
        "Print" => "Impression",
        "Print What" => "Quoi imprimer",
        "Click to add data" => "Cliquez pour ajouter des données",
        "Add header" => "Ajouter un en-tête",
        "Add footer" => "Ajouter un pied de page",
        "(none)" => "(aucun)",
        "Header" => "En-tête",
        "Footer" => "Pied de page",
        "Page\nNumber" => "Numéro de\npage",
        "Number\nof Pages" => "Nombre\nde pages",
        "Current\nDate" => "Date\nactuelle",
        "Current\nTime" => "Heure\nactuelle",
        "File\nPath" => "Chemin\ndu fichier",
        "File\nName" => "Nom du\nfichier",
        "Sheet\nName" => "Nom de la\nfeuille",
        "Go to\nHeader" => "Aller à\nl'en-tête",
        "Go to\nFooter" => "Aller au\npied de page",
        "Page Number" => "Numéro de page",
        "Number of Pages" => "Nombre de pages",
        "Current Date" => "Date actuelle",
        "Current Time" => "Heure actuelle",
        "File Path" => "Chemin du fichier",
        "File Name" => "Nom du fichier",
        "Sheet Name" => "Nom de la feuille",
        "Go to Header" => "Aller à l'en-tête",
        "Go to Footer" => "Aller au pied de page",
        "Ruler" => "Règle",
        "File" => "Fichier",
        "Back" => "Retour",
        "New" => "Nouveau",
        "Open" => "Ouvrir",
        "Info" => "Informations",
        "Save" => "Enregistrer",
        "Save As" => "Enregistrer sous",
        "Export" => "Exporter",
        "Close" => "Fermer",
        "Options" => "Options",
        "Account" => "Compte",
        "Product Information" => "Informations sur le produit",
        "About Local Sheets" => "À propos de Local Sheets",
        "Version" => "Version",
        "Platform" => "Plateforme",
        "Licence" => "Licence",
        "Version, contributors and the AI models that helped" => "Version, contributeurs et les modèles d'IA qui ont aidé",
        "Blank workbook" => "Classeur vide",
        "Recent" => "Récent",
        "No recent workbooks yet." => "Aucun classeur récent pour le moment.",
        "More workbooks" => "Plus de classeurs",
        "Modified" => "Modifié",
        "Not available" => "Indisponible",
        "Just now" => "À l'instant",
        "Yesterday" => "Hier",
        "{n} min ago" => "il y a {n} min",
        "{n} h ago" => "il y a {n} h",
        "{n} days ago" => "il y a {n} jours",
        "{n} weeks ago" => "il y a {n} semaines",
        "{n} months ago" => "il y a {n} mois",
        "{n} years ago" => "il y a {n} ans",
        "Browse…" => "Parcourir…",
        "Not saved yet" => "Pas encore enregistré",
        "Location" => "Emplacement",
        "Sheets" => "Feuilles",
        "Protect Workbook" => "Protéger le classeur",
        "Sheet structure is locked: sheets can't be added, moved, renamed or deleted." => {
            "La structure de la feuille est verrouillée : les feuilles ne peuvent pas être ajoutées, déplacées, renommées ou supprimées."
        }
        "Lock the sheet structure so sheets can't be added, moved, renamed or deleted." => {
            "Verrouiller la structure des feuilles pour qu'elles ne puissent pas être ajoutées, déplacées, renommées ou supprimées."
        }
        "Properties" => "Propriétés",
        "Title" => "Titre",
        "Subject" => "Sujet",
        "Author" => "Auteur",
        "Company" => "Société",
        "Keywords" => "Mots-clés",
        "Description" => "Description",
        "No workbook is open." => "Aucun classeur n'est ouvert.",
        "Save as type" => "Type de fichier",
        "Excel Workbook (*.xlsx)" => "Classeur Excel (*.xlsx)",
        "CSV UTF-8 (Comma delimited) (*.csv)" => "CSV UTF-8 (séparateur point-virgule) (*.csv)",
        "Web Page (*.html)" => "Page web (*.html)",
        "PDF (*.pdf)" => "PDF (*.pdf)",
        "Download" => "Télécharger",
        "A CSV file, web page or PDF is a copy: the workbook keeps its own file." => {
            "Un fichier CSV, une page web ou un PDF est une copie : le classeur conserve son propre fichier."
        }
        "Save the workbook under another name or in another folder." => "Enregistrer le classeur sous un autre nom ou dans un autre dossier.",
        "Print Active Sheets" => "Imprimer les feuilles actives",
        "Print Entire Workbook" => "Imprimer tout le classeur",
        "Fit Sheet on One Page" => "Ajuster la feuille sur une page",
        "Page Setup…" => "Mise en page…",
        "Page {page} of {pages}" => "Page {page} sur {pages}",
        "Nothing to print." => "Rien à imprimer.",
        "Previous page" => "Page précédente",
        "Next page" => "Page suivante",
        "Create PDF" => "Créer un PDF",
        "Save the sheet as a PDF document that keeps its page layout." => {
            "Enregistrer la feuille en tant que document PDF qui conserve sa mise en page."
        }
        "Change File Type" => "Changer le type de fichier",
        "CSV (Comma delimited)" => "CSV (séparateur point-virgule)",
        "Save the active sheet as comma-separated text." => "Enregistrer la feuille active sous forme de texte séparé par des points-virgules.",
        "Web Page (.html)" => "Page web (.html)",
        "Save the workbook as a web page." => "Enregistrer le classeur en tant que page web.",
        "Options|General" => "Général",
        "Options|Save" => "Enregistrer",
        "Show formula bar" => "Afficher la barre de formule",
        "Check for updates at startup" => "Rechercher les mises à jour au démarrage",
        "Enable AutoComplete for cell values" => "Activer la saisie semi-automatique des valeurs de cellule",
        "Save .xlsx workbooks automatically after every change" => "Enregistrer automatiquement les classeurs .xlsx après chaque modification",
        "Workbook calculation" => "Calcul du classeur",
        "Enable iterative calculation" => "Activer le calcul itératif",
        "Maximum Iterations:" => "Nombre maximal d'itérations :",
        "Maximum Change:" => "Écart maximal :",
        "Maximum Iterations must be a whole number from 1 to 32767." => {
            "Le nombre maximal d'itérations doit être un entier compris entre 1 et 32767."
        }
        "Maximum Change must be a number of 0 or more." => "L'écart maximal doit être un nombre supérieur ou égal à 0.",
        "Calculation settings are saved with the workbook." => "Les paramètres de calcul sont enregistrés avec le classeur.",
        "Insert Sheet" => "Insérer une feuille",
        "Rename" => "Renommer",
        "Move or Copy…" => "Déplacer ou copier…",
        "Duplicate" => "Dupliquer",
        "Tab Color" => "Couleur de l'onglet",
        "No Color" => "Sans couleur",
        "Hide" => "Masquer",
        "Unhide…" => "Afficher…",
        "Select All Sheets" => "Sélectionner toutes les feuilles",
        "AutoSave" => "Enregistrement automatique",
        "AutoSave: save after every change (workbooks saved to a file)" => {
            "Enregistrement automatique : enregistrer après chaque modification (classeurs enregistrés dans un fichier)"
        }
        "Previous sheet" => "Feuille précédente",
        "Next sheet" => "Feuille suivante",
        "All sheets" => "Toutes les feuilles",
        "New sheet" => "Nouvelle feuille",
        "Text Box" => "Zone de texte",
        "Macros" => "Macros",
        "Record Macro" => "Enregistrer une macro",
        "Stop Recording" => "Arrêter l’enregistrement",
        "Use Relative References" => "Utiliser les références relatives",
        "Run\nMacro" => "Exécuter la macro",
        "Macros…" => "Macros…",
        "Recording" => "Enregistrement",
        "Stop" => "Arrêter",
        "New Macro" => "Nouvelle macro",
        "Show" => "Afficher",
        "Collapse dialog" => "Réduire la boîte de dialogue",
        "Expand dialog" => "Développer la boîte de dialogue",
        "Settings" => "Paramètres",
        "Exit" => "Quitter",
        "Search commands" => "Rechercher des commandes",
        "Connections" => "Connexions",
        "Paste the API key first: this provider asks for one." => "Collez d'abord la clé d'API : ce fournisseur en demande une.",
        "Choose a provider or type its address first." => "Choisissez d'abord un fournisseur ou saisissez son adresse.",
        "Choose a model first (Fetch models lists them)." => "Choisissez d'abord un modèle (Récupérer les modèles les liste).",
        "Check for\nUpdates…" => "Rechercher des\nmises à jour…",
        "Look for a newer Local Sheets release" => "Rechercher une version plus récente de Local Sheets",
        "Type a command, e.g. freeze, chart, bold…" => "Saisissez une commande, p. ex. figer, graphique, gras…",
        "The provider refused the API key." => "Le fournisseur a refusé la clé d'API.",
        "The provider did not find the model or the address." => "Le fournisseur n'a pas trouvé le modèle ou l'adresse.",
        "The provider's limit was reached. Wait a moment and retry." => "La limite du fournisseur est atteinte. Attendez un instant et réessayez.",
        "The provider is unavailable right now. Retry in a moment." => "Le fournisseur est indisponible pour le moment. Réessayez dans un instant.",
        "The provider took too long to answer." => "Le fournisseur a mis trop de temps à répondre.",
        "Could not reach the provider. Check the address and the network." => {
            "Impossible de joindre le fournisseur. Vérifiez l'adresse et le réseau."
        }
        "The provider answered with an error." => "Le fournisseur a répondu par une erreur.",
        "Details" => "Détails",
        "{app} could not start" => "{app} n’a pas pu démarrer",
        "{app} did not open: none of the graphics drivers of this computer could draw its window." => {
            "{app} ne s’est pas ouvert : aucun des pilotes graphiques de cet ordinateur n’a pu dessiner sa fenêtre."
        }
        "{app} did not open: the chosen graphics could not draw its window." => {
            "{app} ne s’est pas ouvert : l’affichage choisi n’a pas pu dessiner sa fenêtre."
        }
        "What was tried:" => "Ce qui a été essayé :",
        "Updating the video driver, from the maker of the graphics card or through Windows Update, usually solves this." => {
            "Mettre à jour le pilote vidéo, auprès du fabricant de la carte graphique ou par Windows Update, suffit généralement."
        }
        "Updating the system usually solves this: the video driver comes with it." => {
            "Mettre à jour le système suffit généralement : le pilote vidéo en fait partie."
        }
        "To choose the graphics by hand, set the environment variable WGPU_BACKEND to one of {backends} and open {app} again." => {
            "Pour choisir l’affichage vous-même, donnez à la variable d’environnement WGPU_BACKEND l’une des valeurs {backends} et rouvrez {app}."
        }
        "The environment variable WGPU_BACKEND chose these graphics, so nothing else was tried. Remove it and open {app} again." => {
            "La variable d’environnement WGPU_BACKEND a choisi cet affichage, donc rien d’autre n’a été essayé. Supprimez-la et rouvrez {app}."
        }
        "The details are in this file:" => "Les détails sont dans ce fichier :",
        "Answer or close the open dialog first; the update restarts the app." => {
            "Répondez d'abord à la boîte de dialogue ouverte ou fermez-la ; la mise à jour redémarre l'application."
        }
        "Finish or cancel what you are drawing or typing first; the update restarts the app." => {
            "Terminez ou annulez d'abord ce que vous êtes en train de dessiner ou de saisir ; la mise à jour redémarre l'application."
        }
        "Save or cancel the macro you are recording or editing first; the update restarts the app." => {
            "Enregistrez ou annulez d'abord la macro en cours d'enregistrement ou de modification ; la mise à jour redémarre l'application."
        }
        "Save or close your workbooks first; the update restarts the app." => {
            "Enregistrez ou fermez d'abord vos classeurs ; la mise à jour redémarre l'application."
        }
        "Wait for the work in progress to finish first; the update restarts the app." => {
            "Attendez d'abord la fin du travail en cours ; la mise à jour redémarre l'application."
        }
        "Keep copies of unsaved workbooks, to recover them if the app closes unexpectedly" => {
            "Garder des copies des classeurs non enregistrés, pour les récupérer si l'application se ferme de façon inattendue"
        }
        "Minutes between copies:" => "Minutes entre les copies :",
        "Minutes between copies must be a whole number from 1 to 120." => "Les minutes entre les copies doivent être un nombre entier de 1 à 120.",
        "{name}: no recovery copy is made of a workbook whose file has a password. Save it often to keep your changes." => {
            "{name} : aucune copie de récupération n'est faite d'un classeur dont le fichier a un mot de passe. Enregistrez-le souvent pour conserver vos modifications."
        }
        "Answer or close the open dialog before closing." => "Répondez à la boîte de dialogue ouverte ou fermez-la avant de fermer.",
        "Stop recording the macro before closing: its steps are not saved yet." => {
            "Arrêtez l'enregistrement de la macro avant de fermer : ses étapes ne sont pas encore enregistrées."
        }
        "Send or clear the reply typed in the Comments pane before closing." => {
            "Envoyez ou effacez la réponse saisie dans le volet Commentaires avant de fermer."
        }
        "Replace" => "Remplacer",
        "{name} already exists. Do you want to replace it?" => "{name} existe déjà. Voulez-vous le remplacer ?",
        "{name} was saved, but its format does not hold the whole workbook. To keep everything, save the workbook as .xlsx." => {
            "{name} a été enregistré, mais son format ne contient pas tout le classeur. Pour tout conserver, enregistrez le classeur au format .xlsx."
        }
        "Recovery copies can't be written. Save often. Reason: {why}" => {
            "Impossible d'écrire les copies de récupération. Enregistrez souvent. Raison : {why}"
        }
        "Vertical scroll bar" => "Barre de défilement verticale",
        "Horizontal scroll bar" => "Barre de défilement horizontale",
        "AI" => "IA",
        "Recovered: unsaved changes from before Local Sheets closed. The last ones may be missing. Save the workbook to keep them." => {
            "Récupéré : modifications non enregistrées avant la fermeture de Local Sheets. Les dernières peuvent manquer. Enregistrez le classeur pour les conserver."
        }
        "Copies of workbooks with unsaved changes could not be opened, and are still on this computer. To stop this message, delete the folder of each one:" => {
            "Des copies de classeurs contenant des modifications non enregistrées n'ont pas pu être ouvertes et se trouvent toujours sur cet ordinateur. Pour ne plus voir ce message, supprimez le dossier de chacune :"
        }
        "This workbook contains VBA macros. Local Sheets keeps them when you save as .xlsm, but does not run them." => {
            "Ce classeur contient des macros VBA. Local Sheets les conserve lors d'un enregistrement au format .xlsm, mais ne les exécute pas."
        }
        "Edited" => "Modifié",
        "Exporting needs a file picker, which this window doesn't have." => {
            "L'exportation nécessite un sélecteur de fichiers, dont cette fenêtre ne dispose pas."
        }
        "Preview" => "Aperçu",
        "Border preview" => "Aperçu des bordures",
        "Code Editor" => "Éditeur de code",
        "Arrange Windows" => "Réorganiser les fenêtres",
        "Arrange" => "Réorganiser",
        "Tiled" => "Mosaïque",
        "Cascade" => "Cascade",
        "Windows of active workbook" => "Fenêtres du classeur actif",
        "Row height (points):" => "Hauteur de ligne (points) :",
        "Select locked cells" => "Sélectionner les cellules verrouillées",
        "Select unlocked cells" => "Sélectionner les cellules déverrouillées",
        "Insert columns" => "Insérer des colonnes",
        "Delete columns" => "Supprimer des colonnes",
        "This workbook is protected." => "Ce classeur est protégé.",
        "This workbook asks to open the address below. Links can lead to harmful sites or start other programs: open it only if you trust the workbook." => {
            "Ce classeur demande à ouvrir l'adresse ci-dessous. Les liens peuvent mener à des sites dangereux ou lancer d'autres programmes : ouvrez-la seulement si vous faites confiance au classeur."
        }
        "Range:" => "Plage :",
        "Advanced Filter" => "Filtre avancé",
        "Summary rows below detail" => "Lignes de synthèse sous les lignes de détail",
        "Summary columns to right of detail" => "Colonnes de synthèse à droite des colonnes de détail",
        "Resize Table" => "Redimensionner le tableau",
        "New range for the table:" => "Nouvelle plage du tableau :",
        "Paste Name" => "Coller un nom",
        "Square root" => "Racine carrée",
        "Summation" => "Somme",
        "Integral" => "Intégrale",
        "Limit" => "Limite",
        "Brackets that grow" => "Parenthèses extensibles",
        "Matrix" => "Matrice",
        "Delta" => "Delta",
        "Plus or minus" => "Plus ou moins",
        "Times" => "Multiplié par",
        "Divided by" => "Divisé par",
        "Less than or equal to" => "Inférieur ou égal à",
        "Greater than or equal to" => "Supérieur ou égal à",
        "Not equal to" => "Différent de",
        "Infinity" => "Infini",
        "Tends to" => "Tend vers",
        "Edit Equation" => "Modifier l'équation",
        "Insert Equation" => "Insérer une équation",
        "Error at character {n}: {error}" => "Erreur au caractère {n} : {error}",
        "Type an equation in LaTeX, such as x^2 + y^2 = r^2" => "Saisissez une équation en LaTeX, par exemple x^2 + y^2 = r^2",
        "{keys} to apply" => "{keys} pour appliquer",
        "{keys} to insert" => "{keys} pour insérer",
        "Picture in cell" => "Image dans la cellule",
        "Picture: {name}" => "Image : {name}",
        "Most Recently Used" => "Dernières utilisées",
        "Insert Function…" => "Insérer une fonction…",
        "Count Numbers" => "Compter les nombres",
        "Then" => "Alors",
        "Else" => "Sinon",
        "Save Macro" => "Enregistrer la macro",
        "Check Macro" => "Vérifier la macro",
        "Run Macro" => "Exécuter la macro",
        "Debug Macro" => "Déboguer la macro",
        "Macro" => "Macro",
        "This macro is in “{workbook}”. Switch back to it to edit, check or run the macro." => {
            "Cette macro se trouve dans « {workbook} ». Revenez à ce classeur pour modifier, vérifier ou exécuter la macro."
        }
        "The window that was closing has closed already; nothing else was closed." => {
            "La fenêtre en cours de fermeture est déjà fermée ; rien d'autre n'a été fermé."
        }
        "Expand the editor" => "Agrandir l'éditeur",
        "Collapse the editor to this box" => "Réduire l'éditeur à cette zone",
        "Stop debugging" => "Arrêter le débogage",
        "Keep the changes the macro has made so far? They are one undo step either way." => {
            "Conserver les modifications déjà faites par la macro ? Dans les deux cas, elles forment une seule étape d'annulation."
        }
        "Undo Changes" => "Annuler les modifications",
        "Keep Changes" => "Conserver les modifications",
        "Save changes to macro “{name}”?" => "Enregistrer les modifications de la macro « {name} » ?",
        "Description:" => "Description :",
        "Add Step" => "Ajouter une étape",
        "Add a step after the selected one" => "Ajouter une étape après celle sélectionnée",
        "Duplicate the selected step" => "Dupliquer l'étape sélectionnée",
        "Delete the selected step" => "Supprimer l'étape sélectionnée",
        "Check" => "Vérifier",
        "Check the inputs and show on the grid what the macro would change" => {
            "Vérifier les entrées et montrer sur la grille ce que la macro modifierait"
        }
        "Run" => "Exécuter",
        "Run the macro as one undo step" => "Exécuter la macro en une seule étape d'annulation",
        "Step" => "Étape",
        "Run the current step" => "Exécuter l'étape en cours",
        "Start debugging: stop before the first step" => "Démarrer le débogage : arrêt avant la première étape",
        "Continue" => "Continuer",
        "Run to the next breakpoint or the end" => "Exécuter jusqu'au prochain point d'arrêt ou jusqu'à la fin",
        "Run to Here" => "Exécuter jusqu'ici",
        "Run until the selected step" => "Exécuter jusqu'à l'étape sélectionnée",
        "Paused before step {step}" => "En pause avant l'étape {step}",
        "pass {n} of {total}" => "passage {n} sur {total}",
        "at a breakpoint" => "à un point d'arrêt",
        "Runs with:" => "S'exécute avec :",
        "Nothing changed so far" => "Aucune modification pour l'instant",
        "Changed so far: {cells}" => "Modifié jusqu'ici : {cells}",
        "Check shows on the grid what the macro reads and writes. Click a step's gutter to set a breakpoint." => {
            "Vérifier montre sur la grille ce que la macro lit et écrit. Cliquez dans la marge d'une étape pour placer un point d'arrêt."
        }
        "Inputs" => "Entrées",
        "Writes" => "Écrit",
        "Writes over data" => "Écrase des données",
        "Current step" => "Étape en cours",
        "No steps yet. Add Step picks a command, or record one with Automate › Record Macro." => {
            "Aucune étape pour l'instant. Ajouter une étape permet de choisir une commande ; vous pouvez aussi en enregistrer une avec Automatiser › Enregistrer une macro."
        }
        "Breakpoint" => "Point d'arrêt",
        "Breakpoint: the debugger stops before this step" => "Point d'arrêt : le débogueur s'arrête avant cette étape",
        "Run this step (a disabled step is skipped)" => "Exécuter cette étape (une étape désactivée est ignorée)",
        "Repeat for each row" => "Répéter pour chaque ligne",
        "Control: run steps once per row of a range" => "Contrôle : exécuter des étapes une fois par ligne d'une plage",
        "If" => "Si",
        "Control: run steps when a cell meets a condition" => "Contrôle : exécuter des étapes quand une cellule remplit une condition",
        "Stop with message" => "Arrêter avec un message",
        "Control: end the run with a message" => "Contrôle : terminer l'exécution avec un message",
        "Change the command" => "Changer la commande",
        "Add a step" => "Ajouter une étape",
        "Search commands, e.g. bold, sort, set…" => "Rechercher des commandes, p. ex. gras, trier, définir…",
        "No command matches." => "Aucune commande ne correspond.",
        "Rel" => "Rel",
        "Relative: a token that follows the input the macro runs on" => "Relatif : un jeton qui suit l'entrée sur laquelle la macro s'exécute",
        "Abs" => "Abs",
        "Absolute: always these cells" => "Absolu : toujours ces cellules",
        "Tokens" => "Jetons",
        "= {cells} on the example" => "= {cells} dans l'exemple",
        "Select a step to see its settings." => "Sélectionnez une étape pour voir ses paramètres.",
        "Steps here run when the If is true. Add Step puts a step in this branch." => {
            "Les étapes placées ici s'exécutent quand le Si est vrai. Ajouter une étape place une étape dans cette branche."
        }
        "Steps here run when the If is false. Add Step puts a step in this branch." => {
            "Les étapes placées ici s'exécutent quand le Si est faux. Ajouter une étape place une étape dans cette branche."
        }
        "Repeat" => "Répéter",
        "Change…" => "Changer…",
        "Enabled" => "Activée",
        "For each" => "Pour chaque",
        "At most" => "Au plus",
        "Inside, Row (or Column) stands for the current one, e.g. Row.right." => {
            "À l'intérieur, Row (ou Column) désigne la ligne (ou la colonne) en cours, p. ex. Row.right."
        }
        "If cell" => "Si la cellule",
        "doesn't equal" => "est différente de",
        "is greater than" => "est supérieure à",
        "is at least" => "est au moins égale à",
        "is less than" => "est inférieure à",
        "is at most" => "est au plus égale à",
        "is empty" => "est vide",
        "isn't empty" => "n'est pas vide",
        "Message:" => "Message :",
        "Undo what the macro did before stopping" => "Annuler ce que la macro a fait avant l'arrêt",
        "Remove this parameter" => "Supprimer ce paramètre",
        "The ranges the macro works on. Each is checked before the macro runs." => {
            "Les plages sur lesquelles la macro travaille. Chacune est vérifiée avant l'exécution de la macro."
        }
        "No inputs: the macro works on fixed cells only." => "Aucune entrée : la macro ne travaille que sur des cellules fixes.",
        "Shape:" => "Forme :",
        "single cell" => "cellule unique",
        "Data rows:" => "Lignes de données :",
        "at least" => "au moins",
        "at most" => "au plus",
        "Columns:" => "Colonnes :",
        "First row holds column names" => "La première ligne contient les noms des colonnes",
        "Every cell must hold something" => "Chaque cellule doit contenir quelque chose",
        "Each column must hold:" => "Chaque colonne doit contenir :",
        "Example (what Check, Run and Debug use here):" => "Exemple (utilisé ici par Vérifier, Exécuter et Déboguer) :",
        "Use current selection as example" => "Utiliser la sélection actuelle comme exemple",
        "Always run on this range" => "Toujours exécuter sur cette plage",
        "Otherwise the macro runs on the selection" => "Sinon, la macro s'exécute sur la sélection",
        "TRUE or FALSE" => "TRUE ou FALSE",
        "Output anchor (what the Output token stands for):" => "Ancre de sortie (ce que désigne le jeton Output) :",
        "When results would land on cells that hold data:" => "Quand les résultats tomberaient sur des cellules contenant des données :",
        "Ask (overwrite, shift down or shift right)" => "Demander (écraser, décaler vers le bas ou vers la droite)",
        "Don't run" => "Ne pas exécuter",
        "Overwrite the data" => "Écraser les données",
        "Shift the data down" => "Décaler les données vers le bas",
        "Shift the data right" => "Décaler les données vers la droite",
        "Agents and other programs that run the macro get an error instead of the question." => {
            "Les agents et autres programmes qui exécutent la macro reçoivent une erreur au lieu de la question."
        }
        "May use files through: {commands}" => "Peut utiliser des fichiers via : {commands}",
        "{n} step" => "{n} étape",
        "{n} steps" => "{n} étapes",
        "Saved macro “{name}”" => "Macro « {name} » enregistrée",
        "without {keys}: another macro took it while recording" => "sans {keys} : une autre macro a pris ce raccourci pendant l'enregistrement",
        "Recording stopped" => "Enregistrement arrêté",
        "Overwrite them, or move the data out of the way?" => "Les écraser ou décaler les données ?",
        "Overwrite" => "Écraser",
        "Shift Down" => "Décaler vers le bas",
        "Shift Right" => "Décaler vers la droite",
        "Macro “{name}” stopped: {error}" => "Macro « {name} » arrêtée : {error}",
        "Ran macro “{name}”" => "Macro « {name} » exécutée",
        "The question was about “{workbook}”, which is no longer the active workbook, so nothing was done." => {
            "La question concernait « {workbook} », qui n'est plus le classeur actif ; rien n'a donc été fait."
        }
        "Debugging “{name}”" => "Débogage de « {name} »",
        "Open the macro in the step editor" => "Ouvrir la macro dans l'éditeur d'étapes",
        "Stop recording and save the macro" => "Arrêter l'enregistrement et sauvegarder la macro",
        "Scripts in this workbook came from a file and are disabled." => "Les scripts de ce classeur proviennent d'un fichier et sont désactivés.",
        "Trust Scripts" => "Approuver les scripts",
        "Let this workbook's scripts run for the rest of this session" => {
            "Autoriser les scripts de ce classeur à s'exécuter jusqu'à la fin de cette session"
        }
        "Macro name:" => "Nom de la macro :",
        "Step Into" => "Pas à pas détaillé",
        "Open the macro in the step editor and stop before its first step" => {
            "Ouvrir la macro dans l'éditeur d'étapes et s'arrêter avant la première étape"
        }
        "Create" => "Créer",
        "Write a new macro with this name" => "Écrire une nouvelle macro portant ce nom",
        "Delete Macro" => "Supprimer la macro",
        "Do you want to delete macro “{name}”?" => "Voulez-vous supprimer la macro « {name} » ?",
        "Delete Script" => "Supprimer le script",
        "Do you want to delete script “{name}”?" => "Voulez-vous supprimer le script « {name} » ?",
        "Options…" => "Options…",
        "This workbook also has a VBA project. Local Sheets keeps it when you save but does not run it." => {
            "Ce classeur contient aussi un projet VBA. Local Sheets le conserve à l'enregistrement, mais ne l'exécute pas."
        }
        "Run Script" => "Exécuter le script",
        "Shortcut key:" => "Touche de raccourci :",
        "Use a letter from A to Z." => "Utilisez une lettre de A à Z.",
        "Macro Options" => "Options de macro",
        "Use a letter from A to Z for the shortcut." => "Utilisez une lettre de A à Z pour le raccourci.",
        "Selection" => "Sélection",
        "Format Chart Area" => "Format de la zone de graphique",
        "No comments on this sheet yet. Select a cell and choose New Comment." => {
            "Aucun commentaire sur cette feuille pour l'instant. Sélectionnez une cellule et choisissez Nouveau commentaire."
        }
        "Resolved" => "Résolu",
        "Reopen" => "Rouvrir",
        "Resolve" => "Résoudre",
        "Reply…" => "Répondre…",
        "Add Watch (active cell)" => "Ajouter un espion (cellule active)",
        "There are no shapes, pictures or charts on this sheet." => "Cette feuille ne contient ni forme, ni image, ni graphique.",
        "Bring Forward" => "Avancer",
        "Send Backward" => "Reculer",
        "Select a chart to format it." => "Sélectionnez un graphique pour le mettre en forme.",
        "The chart no longer exists." => "Le graphique n'existe plus.",
        "Chart Type" => "Type de graphique",
        "Legend" => "Légende",
        "Elements" => "Éléments",
        "Data Labels" => "Étiquettes de données",
        "Data Table" => "Table de données",
        "Show Data Table" => "Afficher la table de données",
        "Available for column, bar, line, area and compatible combo charts." => {
            "Disponible pour les graphiques en histogramme, à barres, en courbes, en aires et combinés compatibles."
        }
        "Show Legend Keys" => "Afficher les symboles de légende",
        "Horizontal Borders" => "Bordures horizontales",
        "Vertical Borders" => "Bordures verticales",
        "Fill…" => "Remplissage…",
        "Colors & Layout" => "Couleurs et disposition",
        "Colorful" => "En couleur",
        "Monochrome" => "Monochromatique",
        "Layout {n}" => "Disposition {n}",
        "Width" => "Largeur",
        "Height" => "Hauteur",
        "Σ Values" => "Σ Valeurs",
        "Scroll ribbon left" => "Faire défiler le ruban vers la gauche",
        "Scroll ribbon right" => "Faire défiler le ruban vers la droite",
        "Split tabs" => "Séparateur d'onglets",
        "Macros preserved (not executed)" => "Macros conservées (non exécutées)",
        "Click to copy" => "Cliquer pour copier",
        "Numerical Count" => "Nb (nombres)",
        "Minimum" => "Minimum",
        "Maximum" => "Maximum",
        "The cell or chart you're trying to change is on a protected sheet." => {
            "La cellule ou le graphique que vous essayez de modifier se trouve sur une feuille protégée."
        }
        "The text box's worksheet is no longer active." => "La feuille de calcul de la zone de texte n'est plus active.",
        "{name} options" => "Options de {name}",
        "The picture on the clipboard can't be read." => "Impossible de lire l'image du Presse-papiers.",
        "The picture on the clipboard is empty." => "L'image du Presse-papiers est vide.",
        "The picture on the clipboard is too large to paste." => "L'image du Presse-papiers est trop grande pour être collée.",
        "The sheet of the cell being edited was deleted, so the entry was discarded." => {
            "La feuille de la cellule en cours de modification a été supprimée ; la saisie a donc été abandonnée."
        }
        "Sheet protection now hides the code of the cell being edited, so the entry was discarded." => {
            "La protection de la feuille masque désormais le code de la cellule en cours de modification ; la saisie a donc été abandonnée."
        }
        "The cell being edited can't be entered." => "La cellule en cours de modification ne peut pas être validée.",
        "Python mode doesn't start on a cell inside another cell's spill." => {
            "Le mode Python ne démarre pas sur une cellule située dans la plage de propagation d'une autre cellule."
        }
        "Python mode can't start on this cell: its code is hidden on a protected sheet." => {
            "Le mode Python ne peut pas démarrer sur cette cellule : son code est masqué sur une feuille protégée."
        }
        "This workbook's VBA macros could not be loaded and were dropped, so they will not be in the saved file. Keep the original file." => {
            "Les macros VBA de ce classeur n'ont pas pu être chargées et ont été retirées ; elles ne figureront donc pas dans le fichier enregistré. Conservez le fichier d'origine."
        }
        "What this means" => "Ce que cela signifie",
        "{count} items in this file were handled differently. First: {message}" => {
            "{count} éléments de ce fichier ont été traités différemment. Le premier : {message}"
        }
        "Select an available printer in File > Print before submitting." => {
            "Sélectionnez une imprimante disponible dans Fichier > Impression avant l'envoi."
        }
        "The print command did not produce a PDF." => "La commande d'impression n'a pas produit de PDF.",
        "Couldn't decode the generated PDF." => "Impossible de décoder le PDF généré.",
        "A print job is already being submitted." => "Une tâche d'impression est déjà en cours d'envoi.",
        "Printing is unavailable here; export a PDF instead." => "L'impression n'est pas disponible ici ; exportez plutôt un PDF.",
        "A clean-room, open-source, Rust-native spreadsheet. Not affiliated with Microsoft." => {
            "Un tableur open source, écrit en Rust et développé en salle blanche. Non affilié à Microsoft."
        }
        "Report an issue" => "Signaler un problème",
        "Labels in first row and first column" => "Étiquettes dans la première ligne et la première colonne",
        "The input range holds column labels in its first row and sample labels in its first column." => {
            "La plage d'entrée contient les étiquettes des colonnes dans sa première ligne et celles des échantillons dans sa première colonne."
        }
        "Rows per sample:" => "Lignes par échantillon :",
        "Number of Variables:" => "Nombre de variables :",
        "Number of Random Numbers:" => "Nombre de nombres aléatoires :",
        "Distribution:" => "Distribution :",
        "Uniform" => "Uniforme",
        "Binomial" => "Binomiale",
        "Patterned" => "Motif répété",
        "Discrete" => "Discrète",
        "Mean:" => "Moyenne :",
        "Standard deviation:" => "Écart-type :",
        "p Value:" => "Valeur p :",
        "Number of trials:" => "Nombre d'essais :",
        "Lambda:" => "Lambda :",
        "Each number is repeated, then the whole sequence; together they set how many values are written." => {
            "Chaque nombre est répété, puis toute la séquence ; ensemble, ces valeurs déterminent combien de nombres sont écrits."
        }
        "From:" => "De :",
        "In steps of:" => "Par pas de :",
        "Repeating each number (times):" => "Répétitions de chaque nombre :",
        "Repeating each sequence (times):" => "Répétitions de chaque séquence :",
        "Value and Probability Input Range:" => "Plage d'entrée des valeurs et probabilités :",
        "Between:" => "Entre :",
        "And:" => "Et :",
        "Random Seed (blank for a new sequence):" => "Valeur de départ aléatoire (vide pour une nouvelle séquence) :",
        "Sampling Method:" => "Méthode d'échantillonnage :",
        "Periodic" => "Périodique",
        "Random" => "Aléatoire",
        "Number of Samples:" => "Nombre d'échantillons :",
        "Period:" => "Période :",
        "Inverse" => "Inverse",
        "Variable 1 Variance (known):" => "Variance de la variable 1 (connue) :",
        "Variable 2 Variance (known):" => "Variance de la variable 2 (connue) :",
        "Max Evaluations:" => "Nb max. d'évaluations :",
        "Integer Optimality (%):" => "Optimalité des entiers (%) :",
        "Convergence:" => "Convergence :",
        "Mutation Rate:" => "Taux de mutation :",
        "Population Size:" => "Taille de la population :",
        "Random Seed:" => "Valeur de départ aléatoire :",
        "Maximum Generations without Improvement:" => "Nombre maximal de générations sans amélioration :",
        "All Methods" => "Toutes les méthodes",
        "Evolutionary" => "Évolutionnaire",
        "Require Bounds on Variables" => "Exiger des limites pour les variables",
        "Solver Options" => "Options du Solveur",
        "The model was saved to {range}." => "Le modèle a été enregistré dans {range}.",
        "Constraint Cell Reference" => "Référence de cellule de la contrainte",
        "Constraint Operator" => "Opérateur de la contrainte",
        "Constraint Value" => "Valeur de la contrainte",
        "Simplex LP: for linear models; integer and binary constraints by branch and bound." => {
            "Simplex LP : pour les modèles linéaires ; contraintes entières et binaires par séparation et évaluation."
        }
        "Evolutionary: a genetic search for models that aren't smooth; every variable cell needs bounds." => {
            "Évolutionnaire : une recherche génétique pour les modèles non lisses ; chaque cellule variable doit avoir des limites."
        }
        "GRG Nonlinear: a local optimum of a smooth model, from the current values." => {
            "GRG Nonlinear : un optimum local d'un modèle lisse, à partir des valeurs actuelles."
        }
        "Reset All" => "Tout réinitialiser",
        "Load/Save" => "Charger/Enregistrer",
        "Model Range:" => "Plage du modèle :",
        "Load" => "Charger",
        "The model was loaded." => "Le modèle a été chargé.",
        "{range} already holds data. Replace it with the model?" => "{range} contient déjà des données. Les remplacer par le modèle ?",
        "Don't Replace" => "Ne pas remplacer",
        "Needs an optimal or converged solution: Solver stopped before reaching one." => {
            "Nécessite une solution optimale ou convergente : le Solveur s'est arrêté avant d'en atteindre une."
        }
        "Needs Simplex LP or GRG Nonlinear, a Max or Min objective and no integer constraints." => {
            "Nécessite Simplex LP ou GRG Nonlinear, un objectif Max ou Min et aucune contrainte entière."
        }
        "Reports:" => "Rapports :",
        "Answer" => "Réponses",
        "Sensitivity" => "Sensibilité",
        "Limits" => "Limites",
        "{kind}  applies to {ranges}" => "{kind}  s'applique à {ranges}",
        "Start date:" => "Date de début :",
        "Date:" => "Date :",
        "Start time:" => "Heure de début :",
        "End time:" => "Heure de fin :",
        "Time:" => "Heure :",
        "Minimum:" => "Minimum :",
        "Value:" => "Valeur :",
        "Show matching rows in place" => "Filtrer la liste sur place",
        "Copy matching rows elsewhere" => "Copier vers un autre emplacement",
        "List range:" => "Plage de la liste :",
        "Criteria range (optional):" => "Plage de critères (facultatif) :",
        "Copy to:" => "Copier dans :",
        "Unique rows only" => "Extraction sans doublon",
        "Sort On" => "Trier sur",
        "Remove level" => "Supprimer un niveau",
        "Locking cells or hiding formulas has no effect until you protect the worksheet (Review › Protect Sheet)." => {
            "Verrouiller des cellules ou masquer des formules n'a aucun effet tant que vous ne protégez pas la feuille de calcul (Révision › Protéger la feuille)."
        }
        "Or select a category:" => "Ou sélectionnez une catégorie :",
        "No functions match." => "Aucune fonction ne correspond.",
        "Paste name" => "Coller un nom",
        "Paste List" => "Coller une liste",
        "The sheet this dialog was opened on was deleted. Cancel, then open the dialog again on the sheet it should use." => {
            "La feuille sur laquelle cette boîte de dialogue a été ouverte a été supprimée. Annulez, puis rouvrez la boîte de dialogue sur la feuille voulue."
        }
        "Local Sheets is fully drivable by agents. Every menu item, button and gesture is a command:" => {
            "Local Sheets est entièrement pilotable par des agents. Chaque élément de menu, bouton et geste est une commande :"
        }
        "{count} engine commands are available. See docs/mcp.md and docs/control-protocol.md." => {
            "{count} commandes du moteur sont disponibles. Voir docs/mcp.md et docs/control-protocol.md."
        }
        "Do you want to save the changes you made to this workbook?" => "Voulez-vous enregistrer les modifications apportées à ce classeur ?",
        "Return to the original worksheet to insert this picture, or cancel and choose another cell." => {
            "Revenez à la feuille de calcul d'origine pour insérer cette image, ou annulez et choisissez une autre cellule."
        }
        "Synthetic input from the control channel can't open a link: press OK yourself to open it." => {
            "Une saisie simulée par le canal de contrôle ne peut pas ouvrir un lien : appuyez vous-même sur OK pour l'ouvrir."
        }
        "Width: {size} ({pixels} pixels)" => "Largeur : {size} ({pixels} pixels)",
        "Height: {size} ({pixels} pixels)" => "Hauteur : {size} ({pixels} pixels)",
        "Hyperlink" => "Lien hypertexte",
        "(Select All)" => "(Sélectionner tout)",
        "(Select All Search Results)" => "(Sélectionner tous les résultats de la recherche)",
        "(Blanks)" => "(Vides)",
        "Show Details" => "Afficher les détails",
        "Copy Cells" => "Copier les cellules",
        "Fill Series" => "Incrémenter une série",
        "Fill Formatting Only" => "Ne recopier que la mise en forme",
        "Fill Without Formatting" => "Recopier sans la mise en forme",
        "Fill Days" => "Incrémenter les jours",
        "Fill Weekdays" => "Incrémenter les jours ouvrés",
        "Fill Months" => "Incrémenter les mois",
        "Fill Years" => "Incrémenter les années",
        "Auto Fill Options" => "Options de recopie incrémentée",
        "Click once to follow. Click and hold to select this cell." => {
            "Cliquez une fois pour suivre le lien. Cliquez et maintenez pour sélectionner cette cellule."
        }
        "Page {n}" => "Page {n}",
        "Record your actions as a macro" => "Enregistrer vos actions dans une macro",
        "Record steps relative to the cells selected when recording starts, so the macro works on other data" => {
            "Enregistrer les étapes par rapport aux cellules sélectionnées au début de l'enregistrement, pour que la macro fonctionne sur d'autres données"
        }
        "Write a macro step by step" => "Écrire une macro étape par étape",
        "Run a macro on the selection" => "Exécuter une macro sur la sélection",
        "No macros in this workbook" => "Aucune macro dans ce classeur",
        "Table Name:" => "Nom du tableau :",
        "Table name" => "Nom du tableau",
        "Resize\nTable" => "Redimensionner\nle tableau",
        "Header Row" => "Ligne d'en-tête",
        "Total Row" => "Ligne Total",
        "Banded Rows" => "Lignes à bandes",
        "First Column" => "Première colonne",
        "Last Column" => "Dernière colonne",
        "Banded Columns" => "Colonnes à bandes",
        "More Table Styles" => "Autres styles de tableau",
        "Data Table: With Legend Keys" => "Table de données : Avec symboles de légende",
        "Data Table: No Legend Keys" => "Table de données : Sans symboles de légende",
        "Data Table: None" => "Table de données : Aucune",
        "Advanced" => "Avancé",
        "Outline Settings" => "Paramètres du plan",
        "Paste Names…" => "Coller des noms…",
        "Medium" => "Moyen",
        "Table Style Light {n}" => "Style de tableau clair {n}",
        "Table Style Medium {n}" => "Style de tableau moyen {n}",
        "Table Style Dark {n}" => "Style de tableau foncé {n}",
        "¥ Chinese (PRC)" => "¥ Chinois (RPC)",
        "₹ English (India)" => "₹ Anglais (Inde)",
        "CHF German (Switzerland)" => "CHF Allemand (Suisse)",
        "Rp Indonesian" => "Rp Indonésien",
        "₩ Korean" => "₩ Coréen",
        "R$ Portuguese (Brazil)" => "R$ Portugais (Brésil)",
        "₽ Russian" => "₽ Russe",
        "Format Painter" => "Reproduire la mise en forme",
        "Border presets" => "Bordures prédéfinies",
        "Text that Contains" => "Texte qui contient",
        "A Date Occurring" => "Une date se produisant",
        "New Formatting Rule" => "Nouvelle règle de mise en forme",
        "Insert an equation, or pick one from the gallery" => "Insérer une équation ou en choisir une dans la galerie",
        "Insert {symbol}" => "Insérer {symbol}",
        "Letter" => "Lettre US",
        "Legal" => "Légal US",
        "Tabloid" => "Tabloïd",
        "Executive" => "Executive",
        "Japanese Postcard" => "Carte postale japonaise",
        "Japanese Double Postcard" => "Carte postale double japonaise",
        "Japanese Envelope #3" => "Enveloppe japonaise n° 3",
        "Japanese Envelope #4" => "Enveloppe japonaise n° 4",
        "Japanese Envelope Kaku #2" => "Enveloppe japonaise Kaku n° 2",
        "Japanese Envelope Kaku #3" => "Enveloppe japonaise Kaku n° 3",
        "B4 (ISO)" => "B4 (ISO)",
        "B5 (ISO)" => "B5 (ISO)",
        "B6 (ISO)" => "B6 (ISO)",
        "Sheet" => "Feuille",
        "Can't Undo" => "Impossible d'annuler",
        "Undo {action}" => "Annuler : {action}",
        "Theme" => "Thème",
        "New\nWindow" => "Nouvelle\nfenêtre",
        "New Window" => "Nouvelle fenêtre",
        "Arrange\nAll" => "Réorganiser\ntout",
        "Arrange All" => "Réorganiser tout",
        "Switch\nWindows" => "Changer de\nfenêtre",
        "Switch Windows" => "Changer de fenêtre",
        "row" => "ligne",
        "column" => "colonne",
        "range" => "plage",
        "value" => "valeur",
        "parameter" => "paramètre",
        "times" => "fois",
        "any" => "indifférent",
        "anything" => "tout contenu",
        "numbers" => "nombres",
        "text" => "texte",
        "dates" => "dates",
        "equals" => "est égale à",
        "contains" => "contient",
        "script" => "script",
        "Quadratic formula" => "Formule quadratique",
        "Binomial theorem" => "Formule du binôme",
        "Area of a circle" => "Aire d'un cercle",
        "Euler's identity" => "Identité d'Euler",
        "2×2 matrix" => "Matrice 2×2",
        "Pie chart" => "Graphique en secteurs",
        "Plus" => "Plus",
        "Minus" => "Moins",
        "Lock" => "Cadenas",
        "Picture" => "Image",
        "Book" => "Livre",
        "Folder" => "Dossier",
        "Calculator" => "Calculatrice",
        "Pen" => "Stylo",
        "Trace" => "Repérage",
        "Scroll up" => "Défiler vers le haut",
        "Scroll down" => "Défiler vers le bas",
        "Scroll left" => "Défiler vers la gauche",
        "Scroll right" => "Défiler vers la droite",
        "Anova: Two-Factor With Replication" => "Analyse de variance : deux facteurs avec répétition d'expérience",
        "Anova: Two-Factor Without Replication" => "Analyse de variance : deux facteurs sans répétition d'expérience",
        "Fourier Analysis" => "Analyse de Fourier",
        "Random Number Generation" => "Génération de nombres aléatoires",
        "Sampling" => "Échantillonnage",
        "z-Test: Two Sample for Means" => "Test z : deux échantillons pour les moyennes",
        "of:" => "de :",
        "Leave it empty when no step uses Output. A token such as Input.right keeps it beside the data." => {
            "Laissez vide quand aucune étape n'utilise Output. Un jeton comme Input.right garde la sortie à côté des données."
        }
        "Cancel" => "Annuler",
        "Don't Save" => "Ne pas enregistrer",
        "Do you want to save the changes you made to {title}?" => "Voulez-vous enregistrer les modifications apportées à {title} ?",
        "Open a workbook first." => "Ouvrez d'abord un classeur.",
        "Select the table to format first." => "Sélectionnez d'abord le tableau à mettre en forme.",
        "Close the macro step editor first: it keeps its window until it closes itself, so its steps and debug run are not lost." => {
            "Fermez d'abord l'éditeur d'étapes de la macro : il garde sa fenêtre jusqu'à ce qu'il se ferme lui-même, pour ne perdre ni ses étapes ni le débogage."
        }
        _ => return None,
    })
}
