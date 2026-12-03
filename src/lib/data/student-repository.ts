import type { CreateStudentInput, Student } from "./types";

export interface StudentRepository {
  listStudents(): Promise<Student[]>;
  createStudent(input: CreateStudentInput): Promise<Student>;
}
