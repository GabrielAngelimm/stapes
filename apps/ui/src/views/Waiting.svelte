<!-- O que uma janela mostra enquanto o motor não responde, ou quando ele é de outra versão do Stapes. -->
<script lang="ts">
  import Mark from "../lib/components/Mark.svelte";

  let { outdated }: { outdated: boolean } = $props();

  const [title, about] = $derived(
    outdated
      ? ["O Stapes foi atualizado", "Saia dele pelo ícone ao lado do relógio e abra de novo."]
      : ["Esperando o Stapes", "Ele está abrindo. Só um instante."],
  );
</script>

<div class="waiting" role="status">
  <Mark size={32} plate="ink" />
  <p class="heading">{title}</p>
  <p class="caption muted">{about}</p>
</div>

<style>
  .waiting {
    display: grid;
    justify-items: center;
    gap: var(--space-1);
    padding: var(--space-8) var(--space-6);
    text-align: center;
    text-wrap: balance;
  }
  .heading {
    margin-top: var(--space-3);
  }
</style>
