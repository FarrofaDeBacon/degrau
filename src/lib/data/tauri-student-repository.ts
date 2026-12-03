import { invoke } from "@tauri-apps/api/core";
import type { StudentRepository } from "./student-repository";
import type { CreateStudentInput, Student, UpdateStudentInput } from "./types";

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

  async archiveStudent(id: string): Promise<void> {
    return invoke<void>("archive_student", {
      payload: { id },
    });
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
