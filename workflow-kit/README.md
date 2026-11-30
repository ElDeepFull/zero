# workflow-kit

Un processus d'ingénierie **en fichiers**, copiable dans n'importe quel projet. Une idée vague
entre par `/scope` et ressort livrée, vérifiée, testée, documentée.

## Qu'est-ce que c'est

```
idée → scope → architect → develop → check verify → test → check review → document → sync
                          └──── debug ────┘ (n'importe quand, quand ça casse)
```

Neuf phases, une par préoccupation. L'état vit dans des fichiers (`docs/scope/`, `docs/specs/`,
`AGENTS.md`, `design.md`), pas dans une conversation : le travail survit aux sessions et se
partage en équipe. On ne lance que ce dont un changement a besoin.

Deux règles non négociables, héritées du format d'origine :

1. **L'ingénieur décide, l'IA recommande.** Aucune vérification ou critique n'est lancée à ta
   place, aucune décision n'est prise en silence.
2. **Des suggestions, jamais des portes.** `done` est ton appel ; une étape sautée est notée
   comme sautée. La seule chose demandée est qu'une décision structurelle soit *écrite* (une
   spec), pas qu'un check soit passé.

## Installer dans un projet

```sh
./install.sh /chemin/vers/mon-projet          # base "docs" par défaut
./install.sh /chemin/vers/mon-projet .workflow # si docs/ est un site publié
```

Cela copie trois fichiers et crée deux dossiers vides, sans jamais écraser l'existant :

```
mon-projet/
├── WORKFLOW.md            ← le playbook complet
└── docs/                  (ou .workflow/)
    ├── templates/spec.md   ← gabarit de spec de décision
    ├── templates/scope.md  ← gabarit de scope
    ├── specs/              ← les specs que tu vas écrire
    └── scope/              ← le scope que tu vas écrire
```

## Utiliser

1. Lire `WORKFLOW.md` (10 minutes).
2. Nouveau projet : `/scope` sur l'idée. Code existant : `/audit` d'abord.
3. Copier `templates/spec.md` dans `docs/specs/0001-ma-decision.md` quand une décision se présente.

## Origine

Méthode adaptée de [`jsmastery-pro/skills`](https://github.com/jsmastery-pro/skills) (format
Agent Skills de Claude Code). Ici on a **gardé le workflow, jeté le format** : trois fichiers
plats au lieu d'une douzaine par skill, lisibles par n'importe quel agent, sans installation.
