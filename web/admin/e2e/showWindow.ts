// Whether the tests' browser runs hidden: always, unless CLAVREN_SHOW_TEST_WINDOW is exactly "1".

export function headlessFor(env: NodeJS.ProcessEnv): boolean {
  return env.CLAVREN_SHOW_TEST_WINDOW !== "1";
}
