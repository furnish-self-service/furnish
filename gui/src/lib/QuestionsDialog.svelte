<script lang="ts">
  import Description from './Description.svelte';
  // A collection's required options ("What do you work on?"), asked when it is added and on each
  // launch until answered. "Later" postpones: that collection's apps can't be installed meanwhile.
  import FolderInput from './FolderInput.svelte';
  import type { Option } from './api';
  import { store, unansweredCollections, answerQuestions, postponeQuestions, optionLabel, optionDescription, optionValueLabel } from './state.svelte';
  import { t } from './i18n.svelte';

  let dialog = $state<HTMLDialogElement>();
  const collections = $derived(store.asking ? unansweredCollections() : []);
  /** Answers so far, as JSON for choices and plain text for inputs, by collection and option. */
  let answers = $state<Record<string, Record<string, string>>>({});

  $effect(() => {
    if (collections.length && dialog && !dialog.open) {
      // Every question starts unanswered, including yes/no questions.
      answers = Object.fromEntries(
        collections.map((c) => [c.name, Object.fromEntries(c.options.filter((o) => o.missing).map((o) => [o.name, '']))]),
      );
      dialog.showModal();
    }
  });

  const choices = (o: Option) =>
    o.choices.length ? o.choices : o.type === 'bool' ? [{ value: true }, { value: false }] : [];
  const complete = $derived(collections.every((c) => c.options.filter((o) => o.missing).every((o) => answers[c.name]?.[o.name])));

  function close() {
    postponeQuestions();
    dialog?.close();
  }
  async function save() {
    const parsed = collections.flatMap((c) =>
      c.options
        .filter((o) => o.missing && answers[c.name]?.[o.name])
        .map((o) => {
          const raw = answers[c.name][o.name];
          const value = choices(o).length || o.type === 'int' ? JSON.parse(raw) : raw;
          return { collection: c.name, name: o.name, value };
        }),
    );
    store.asking = false; // answered, not postponed
    dialog?.close();
    await answerQuestions(parsed);
  }
</script>

<dialog bind:this={dialog} onclose={() => store.asking && postponeQuestions()} aria-labelledby="questions-title">
  <h2 id="questions-title">
    {#if collections.length === 1 && collections[0].icon}
      <picture>
        {#if collections[0].iconDark}<source media="(prefers-color-scheme: dark)" srcset={collections[0].iconDark} />{/if}
        <img src={collections[0].icon} alt="" width="32" height="32" />
      </picture>
    {/if}
    {collections.length === 1 ? t('questions.asks', { collection: collections[0].name }) : t('questions.title')}
  </h2>
  <p>{t('questions.text')}</p>
  {#each collections as c (c.name)}
    <section>
      {#if collections.length > 1}
        <h3>
          {#if c.icon}
            <picture>
              {#if c.iconDark}<source media="(prefers-color-scheme: dark)" srcset={c.iconDark} />{/if}
              <img src={c.icon} alt="" width="22" height="22" />
            </picture>
          {/if}
          {c.name}
        </h3>
      {/if}
      {#each c.options.filter((o) => o.missing) as o (o.name)}
        {@const field = `question-${c.name}-${o.name}`}
        {@const description = optionDescription(c.name, o)}
        <div class="question">
          {#if choices(o).length}
            <fieldset data-question={o.name}>
              <legend class="label">{optionLabel(c.name, o)}</legend>
              {#if description}<div class="desc"><Description text={description} collection={c.name} /></div>{/if}
              {#each choices(o) as choice}
                {@const raw = JSON.stringify(choice.value)}
                <label class="choice">
                  <input type="radio" name={JSON.stringify([c.name, o.name])} value={raw}
                    checked={answers[c.name]?.[o.name] === raw}
                    onchange={() => answers[c.name][o.name] = raw} />
                  <span>{optionValueLabel(c.name, o, choice.value)}</span>
                </label>
              {/each}
            </fieldset>
          {:else}
            <label class="label" for={field}>{optionLabel(c.name, o)}</label>
            {#if description}<div class="desc"><Description text={description} collection={c.name} /></div>{/if}
            {#if o.type === 'string' && o.folder}
              <FolderInput id={field} question={o.name} value={answers[c.name]?.[o.name] ?? ''}
                onvalue={(path) => answers[c.name][o.name] = path} />
            {:else}
              <input id={field} data-question={o.name} type={o.type === 'int' ? 'number' : 'text'} bind:value={answers[c.name][o.name]} />
            {/if}
          {/if}
        </div>
      {/each}
    </section>
  {/each}
  <div class="actions">
    <button class="secondary" onclick={close}>{t('questions.later')}</button>
    <button class="primary" disabled={!complete} onclick={save}>{t('questions.save')}</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(32rem, calc(100vw - 2rem));
    padding: 1.5rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-raised);
  }
  dialog::backdrop {
    background: rgb(10 25 28 / 0.4);
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin: 0;
    font: 700 1.4rem var(--font-display);
  }
  h2 img {
    border-radius: 8px;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin: 1.25rem 0 0.25rem;
    font: 650 1rem var(--font-display);
  }
  h3 img {
    border-radius: 6px;
  }
  p {
    color: var(--ink-soft);
    line-height: 1.5;
  }
  .question {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.3rem;
    margin-top: 1rem;
    overflow-wrap: anywhere;
  }
  fieldset, legend {
    min-width: 0;
    max-width: 100%;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .choice {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    padding: 0.45rem 0.6rem;
    margin-top: 0.3rem;
    border: 1px solid var(--line);
    border-radius: 10px;
    line-height: 1.4;
    cursor: pointer;
  }
  .choice:has(:checked) {
    background: var(--accent-soft);
    border-color: var(--accent);
  }
  input[type="radio"] {
    flex: none;
    margin: 0;
    accent-color: var(--accent);
  }
  .label {
    font-weight: 600;
  }
  .desc {
    font-size: 0.85rem;
    color: var(--muted);
  }
  input:not([type="radio"]) {
    min-width: 0;
    padding: 0.5rem 0.7rem;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--surface);
    color: var(--ink);
    font: 0.95rem var(--font-body);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1.5rem;
  }
</style>
