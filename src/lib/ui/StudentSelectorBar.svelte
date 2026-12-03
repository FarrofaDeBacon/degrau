<script lang="ts">
  import { Archive, Pencil, User, UserPlus } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import type { Student } from "$lib/data";
  import Button from "./Button.svelte";

  interface Props {
    students: Student[];
    currentStudent: Student;
    onSelectStudent: (studentId: string) => void;
    onCreateClick: () => void;
    onEditClick: () => void;
    onArchiveClick: () => void;
  }

  let {
    students,
    currentStudent,
    onSelectStudent,
    onCreateClick,
    onEditClick,
    onArchiveClick,
  }: Props = $props();
</script>

<section
  class="flex flex-col gap-4 rounded-xl border border-border bg-surface p-5 shadow-xs sm:flex-row sm:items-center sm:justify-between"
  aria-label={$_("home.studentBarLabel")}
  data-testid="student-selector-bar"
>
  <div class="flex flex-wrap items-center gap-3">
    <div
      class="flex h-10 w-10 items-center justify-center rounded-full bg-primary-subtle text-primary"
      aria-hidden="true"
    >
      <User class="h-5 w-5" />
    </div>

    <div class="space-y-0.5">
      <p class="text-xs font-medium text-text-muted">
        {$_("home.studentBarLabel")}
      </p>
      <div class="flex flex-wrap items-center gap-2">
        <select
          aria-label={$_("home.selectStudentLabel")}
          data-testid="student-select"
          value={currentStudent.id}
          onchange={(e) => onSelectStudent(e.currentTarget.value)}
          class="h-9 rounded-md border border-input bg-surface px-3 text-base font-bold text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          {#each students as student (student.id)}
            <option value={student.id}>{student.name}</option>
          {/each}
        </select>

        {#if currentStudent.birth_year}
          <span class="tabular-nums text-xs text-text-muted">
            ({currentStudent.birth_year})
          </span>
        {/if}
      </div>
    </div>
  </div>

  <div class="flex flex-wrap items-center gap-2">
    <Button
      variant="secondary"
      size="sm"
      data-testid="new-student-btn"
      onclick={onCreateClick}
    >
      <UserPlus class="h-4 w-4" aria-hidden="true" />
      <span>{$_("home.newStudentButton")}</span>
    </Button>

    <Button
      variant="ghost"
      size="sm"
      data-testid="edit-student-btn"
      onclick={onEditClick}
    >
      <Pencil class="h-4 w-4" aria-hidden="true" />
      <span>{$_("home.editStudentButton")}</span>
    </Button>

    <Button
      variant="ghost"
      size="sm"
      data-testid="archive-student-btn"
      onclick={onArchiveClick}
    >
      <Archive class="h-4 w-4" aria-hidden="true" />
      <span>{$_("home.archiveStudentButton")}</span>
    </Button>
  </div>
</section>
