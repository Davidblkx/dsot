<script lang="ts" module>
  export interface Person {
    id: string
    name: string
    disambiguation: string | null
  }
</script>

<script lang="ts">
  interface Props {
    /** Like `Composers`. */
    label: string
    /** What one of them is called. */
    noun: string
    chosen: Person[]
    choices: Person[]
  }
  let { label, noun, chosen = $bindable(), choices }: Props = $props()
  let selected = $state('')
  let left = $derived(choices.filter(({ id }) => !chosen.some((person) => person.id === id)))
  const named = (person: Person) =>
    person.disambiguation ? `${person.name} (${person.disambiguation})` : person.name

  function add() {
    const person = left.find(({ id }) => id === selected)
    if (person) chosen = [...chosen, person]
    selected = ''
  }
</script>

<fieldset class="field">
  <legend>{label}</legend>
  {#if chosen.length > 0}
    <ul class="row" aria-label={label}>
      {#each chosen as person (person.id)}
        <li class="badge">
          {named(person)}
          <button
            type="button"
            aria-label="Remove {person.name}"
            onclick={() => (chosen = chosen.filter(({ id }) => id !== person.id))}
          >
            ×
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <select bind:value={selected} onchange={add} aria-label="Add {noun}" disabled={left.length === 0}>
    <option value="">{left.length === 0 ? `There is no other ${noun}` : `Add ${noun}…`}</option>
    {#each left as person (person.id)}<option value={person.id}>{named(person)}</option>{/each}
  </select>
</fieldset>

<style>
  legend {
    padding: 0;
    margin-bottom: var(--space-1);
    font-weight: 550;
  }

  li button {
    padding: 0 var(--space-1);
    background: none;
    border: 0;
    cursor: pointer;
  }
</style>
