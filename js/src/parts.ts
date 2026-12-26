/** Turns what somebody calls back with into something to loop over; nothing is lost when it comes faster than it is read. */
export async function* parts<T>(run: (hear: (part: T) => boolean) => Promise<unknown>, stop?: () => void): AsyncGenerator<T, void, void> {
  const waiting: T[] = []
  let goesOn = true
  let over = false
  let wake = () => {}
  const running = run((part) => {
    waiting.push(part)
    wake()
    return goesOn
  }).finally(() => {
    over = true
    wake()
  })
  running.catch(() => undefined) // it is thrown below, after the last part
  try {
    for (;;) {
      while (waiting.length) yield waiting.shift()!
      if (over) break
      await new Promise<void>((resolve) => (wake = resolve))
    }
    await running
  } finally {
    goesOn = false
    if (!over) stop?.()
    await running.catch(() => undefined)
  }
}
