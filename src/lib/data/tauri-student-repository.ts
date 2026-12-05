import { invoke } from "@tauri-apps/api/core";
import type { StudentRepository } from "./student-repository";
import {
  isPanelSessionExpiredError,
  isParentSessionRequiredError,
  PanelSessionExpiredError,
  ParentSessionRequiredError,
  type CreateStudentInput,
  type Student,
  type UpdateStudentInput,
} from "./types";

function mapStudentAuthError(err: unknown): Error {
  if (isParentSessionRequiredError(err)) {
    return new ParentSessionRequiredError(
      err instanceof Error ? err.message : String(err),
    );
  }
  if (isPanelSessionExpiredError(err)) {
    return new PanelSessionExpiredError(
      err instanceof Error ? err.message : String(err),
    );
  }
  return err instanceof Error ? err : new Error(String(err));
}

export class TauriStudentRepository implements StudentRepository {
  async listStudents(): Promise<Student[]> {
    return invoke<Student[]>("list_students");
  }

  async createStudent(input: CreateStudentInput): Promise<Student> {
    return invoke<Student>("create_student", {
      payload: {
        name: input.name,
        birth_year: input.birth_year ?? null,
      },
    });
  }

  async updateStudent(input: UpdateStudentInput): Promise<Student> {
    return invoke<Student>("update_student", {
      payload: {
        id: input.id,
        name: input.name,
        birth_year: input.birth_year ?? null,
      },
    });
  }

  async archiveStudent(id: string, panelToken?: string | null): Promise<void> {
    try {
      return await invoke<void>("archive_student", {
        payload: { id, panel_token: panelToken ?? null },
      });
    } catch (err) {
      throw mapStudentAuthError(err);
    }
  }

  async getCurrentStudent(): Promise<Student | null> {
    return invoke<Student | null>("get_current_student");
  }

  async setCurrentStudent(studentId: string): Promise<Student> {
    return invoke<Student>("set_current_student", {
      payload: { student_id: studentId },
    });
  }
}
