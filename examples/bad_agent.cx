// This agent tries to use 'deploy' but doesn't declare it.
// Flux catches this at type-check time — never reaches runtime.

agent BrokenAgent capabilities[search, summarize] {

  intent "deploy without permission" {
    using search, deploy

    results: Uncertain<Result[]> = search("something")
    deployed: Uncertain<bool>   = deploy("prod")

    return deployed
  }
}

run BrokenAgent."deploy without permission"()
