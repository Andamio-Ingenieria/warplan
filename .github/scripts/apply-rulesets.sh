#!/usr/bin/env bash
set -euo pipefail

# Aplica rulesets de protección para main y tags v* una vez que el repositorio
# sea público o cuente con GitHub Pro/Team.
REPO="${1:-Andamio-Ingenieria/warplan}"

echo "Aplicando protección en rama main para $REPO..."
gh api --method PUT "repos/$REPO/branches/main/protection" --input - <<'EOF'
{
  "required_status_checks": {
    "strict": true,
    "contexts": [
      "Frontend (typecheck & tests)",
      "Backend Rust (tests)"
    ]
  },
  "enforce_admins": true,
  "required_pull_request_reviews": {
    "dismiss_stale_reviews": true,
    "require_code_owner_reviews": true,
    "required_approving_review_count": 1,
    "require_last_push_approval": true
  },
  "restrictions": null,
  "required_linear_history": false,
  "allow_force_pushes": false,
  "allow_deletions": false,
  "block_creations": false
}
EOF

echo "Aplicando ruleset de tags v* (solo mantenedores/admins) para $REPO..."
gh api --method POST "repos/$REPO/rulesets" --input - <<'EOF'
{
  "name": "Proteger tags de release (v*)",
  "target": "tag",
  "enforcement": "active",
  "bypass_actors": [
    {
      "actor_id": 5,
      "actor_type": "RepositoryRole",
      "bypass_mode": "always"
    }
  ],
  "conditions": {
    "ref_name": {
      "include": ["refs/tags/v*"],
      "exclude": []
    }
  },
  "rules": [
    { "type": "creation" },
    { "type": "update" },
    { "type": "deletion" },
    { "type": "non_fast_forward" }
  ]
}
EOF

echo "Listo. Verifica también en GitHub Settings -> Actions -> General:"
echo "  Fork pull request workflows from outside collaborators -> Require approval for all outside collaborators"
