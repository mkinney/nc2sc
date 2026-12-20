## #67 - .coor.toml: the coor broker of this repository

**Decided.** `.coor.toml` at the root of the repository has one key, `worker_url`, the HTTPS address of the coor broker that coordinates the agents of this repository. It has no `channel` key, so the channel is `mkinney/nc2sc`, the repository name.

**Why.** `coor join <owner/repo>` reads `.coor.toml` from the default branch to find the broker (NeoTech/agent-swarm `docs/install.md`, "Owner checklist", step 2). With it, agents lease issues with `coor next` (two agents never get the same issue) and reserve reviews with `coor queue`. This is a publishing decision (AGENTS.md): the address becomes public. It is public by design: the broker refuses every request without a channel token, and a token comes only from a GitHub sign-in with explicit repository access or from an admin.

**Dropped.** Giving the address to each agent by hand (`coor join --worker-url`): it works, but each new agent needs it from someone, and a changed address must reach each of them. A shared channel with CamCraftLabs: the two repositories have separate issue lists, and one lease list would mix them.

**Cost to change.** Edit or remove the one line. Agents that already joined keep their settings; a new broker address needs `coor join --force` on each agent.
