# Open decisions

Review findings that are confirmed but wait for a maintainer decision, because they need a schema
migration, a change of published identity, or native qualification on a target this project cannot
test locally. Each entry gives the evidence, the options and a recommendation.

**None is open.** The nine that stood here were settled on 2027-01-01, each in a commit of its own
that says "This settles open decision N". Two of them change Windows code that has only been
compiled, not run: the login entry for a moved application and the name of the private pipe. They
belong to the native Windows qualification that the [threat model](threat-model.md) asks for.
