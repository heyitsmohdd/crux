// Flux Language v0.1 — Research Agent Demo
// Demonstrates: probabilistic types, capability checking,
// intent/instruction separation, parallel execution, transactions

agent Researcher capabilities[search, read_url, summarize] {

  memory working currentQuery: str
  memory longterm learnedFacts: str[]

  intent "research {topic}" {
    using search, read_url, summarize
    budget tokens = 3000
    terminate when confidence(summary) > 0.8 or attempts > 3

    results: Uncertain<Result[]> = search(topic)

    parallel {
      page1: Uncertain<Page> = read_url(results[0].url)
      page2: Uncertain<Page> = read_url(results[1].url)
    }

    summary: Uncertain<Summary> = summarize(page1, topic)

    return summary
  }
}

agent DeployAgent capabilities[write_file, deploy] {

  intent "write and deploy config" {
    using write_file, deploy
    budget tokens = 500

    transaction {
      written: Uncertain<bool> = write_file("config.json", "data")
      deployed: Uncertain<bool> = deploy("api-service")
    }

    return deployed
  }
}

run Researcher."research {topic}"("quantum computing")
run DeployAgent."write and deploy config"()
