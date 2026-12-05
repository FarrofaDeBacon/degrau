import type { CreateStudentInput, Student, UpdateStudentInput } from "./types";

export interface StudentRepository {
  listStudents(): Promise<Student[]>;
  createStudent(input: CreateStudentInput): Promise<Student>;
  updateStudent(input: UpdateStudentInput): Promise<Student>;
  archiveStudent(id: string, panelToken?: string | null): Promise<void>;
  getCurrentStudent(): Promise<Student | null>;
  setCurrentStudent(studentId: string): Promise<Student>;
}
