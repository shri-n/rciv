<script lang="ts">
  import { push } from "svelte-spa-router";
  import Icon from "$components/Icon.svelte";
</script>

<div class="wrap fade-up">
  <div class="panel box">
    <p class="code">404</p>
    <h1>This page doesn’t exist</h1>
    <p class="muted">The link may be old, or the route changed.</p>
    <button class="btn-amber mt-4" onclick={() => push("/")}>Back to Home</button>
  </div>
</div>

<style>
  .wrap {
    display: grid;
    place-items: center;
    padding-top: 10vh;
  }
  .box {
    padding: 2rem 2.2rem;
    text-align: center;
    max-width: 420px;
  }
  .code {
    color: var(--accent);
    font-weight: 800;
    font-size: 11.5px;
    letter-spacing: 0.15em;
    margin: 0 0 0.5rem;
  }
  h1 {
    font-size: 19.5px;
    font-weight: 800;
    margin: 0 0 0.4rem;
  }
  p.muted {
    margin: 0;
    font-size: 12.5px;
  }
</style>
