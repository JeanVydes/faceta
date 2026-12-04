# Releasing Faceta

## Source builds and registry publication

The project builds as a multi-crate Cargo workspace. Applications are intended to depend on the `faceta` facade. The implementation crates currently use `publish = false` and the facade links to them through path dependencies.

Cargo requires registry versions for the runtime dependencies of a package published to crates.io. A facade made only of re-exports can keep the implementation crates independent and publishable after they are registered as dependencies. Applications would still declare only `faceta`, and the implementation records would be visible on crates.io. Keeping the implementation crates private supports distribution from Git or a source checkout. The registry decision is open. [Cargo's rules for local paths and registry versions](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#local-paths-in-published-crates).

Until that decision is made, develop and test the workspace from source. CI checks the facade without default features and with each backend or inspection feature in isolation. Registry packaging remains an explicit prerequisite in the release workflow.

## Release workflow

`0.0.0` marks the repository scaffold. The release check rejects that version. Once registry distribution is decided, align the crate manifests and update the registry checks before the first publish. Prepare a release PR with the package version, changelog, and lockfile. Create an annotated `vX.Y.Z` tag on the reviewed commit and push that tag. Tags and published crate versions are immutable.

Open the **Release** workflow on `main` and enter the tag with **Publish** unchecked. It checks that the tag is annotated, reachable from `main`, and equal to the facade version. The workflow packages the tagged source and then runs the CI matrix without registry credentials. Publication jobs require an explicit **Publish** selection and a successful package verification and CI run.

The first crates.io publication of a new crate needs an authorized registry account. After the first publication, use [Trusted Publishing](https://crates.io/docs/trusted-publishing) for later runs. The workflow is wired to the GitHub environment `crates-io`, repository `JeanVydes/faceta`, and workflow filename `release.yml`. If implementation crates become registry dependencies, update the release workflow to publish them in dependency order before publishing the facade. Keep authors' applications pointed at the public facade.
