import Nav from './components/Nav'
import Hero from './components/Hero'
import Features from './components/Features'
import CodeExample from './components/CodeExample'
import Footer from './components/Footer'

export default function App() {
  return (
    <>
      <Nav />
      <main>
        <Hero />
        <Features />
        <CodeExample />
      </main>
      <Footer />
    </>
  )
}
