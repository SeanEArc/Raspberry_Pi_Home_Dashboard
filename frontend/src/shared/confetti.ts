/** A short confetti burst from a point on screen, drawn on a temporary
 *  full-screen canvas that removes itself when the pieces have fallen. */

const COLORS = ['#e9cba7', '#f4efe8', '#d9a86c', '#b48ee0', '#8fd3c1', '#f28b82']
const PIECES = 90
const DURATION_MS = 4000
const GRAVITY = 0.1

interface Piece {
  x: number
  y: number
  vx: number
  vy: number
  size: number
  color: string
  angle: number
  spin: number
}

export function popConfetti(originX: number, originY: number) {
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return

  const canvas = document.createElement('canvas')
  const ratio = window.devicePixelRatio || 1
  canvas.width = window.innerWidth * ratio
  canvas.height = window.innerHeight * ratio
  Object.assign(canvas.style, {
    position: 'fixed',
    inset: '0',
    width: '100%',
    height: '100%',
    pointerEvents: 'none',
    zIndex: '1000',
  })
  canvas.setAttribute('aria-hidden', 'true')
  document.body.appendChild(canvas)
  const ctx = canvas.getContext('2d')
  if (!ctx) {
    canvas.remove()
    return
  }
  ctx.scale(ratio, ratio)

  // Pieces shoot up and outward in a cone, like a party popper.
  const pieces: Piece[] = Array.from({ length: PIECES }, () => {
    const direction = -Math.PI / 2 + (Math.random() - 0.5) * 1.6
    const speed = 5 + Math.random() * 6
    return {
      x: originX,
      y: originY,
      vx: Math.cos(direction) * speed,
      vy: Math.sin(direction) * speed,
      size: 5 + Math.random() * 5,
      color: COLORS[Math.floor(Math.random() * COLORS.length)],
      angle: Math.random() * Math.PI,
      spin: (Math.random() - 0.5) * 0.15,
    }
  })

  const start = performance.now()
  const frame = (now: number) => {
    const elapsed = now - start
    ctx.clearRect(0, 0, window.innerWidth, window.innerHeight)
    ctx.globalAlpha = Math.max(0, 1 - elapsed / DURATION_MS)
    for (const piece of pieces) {
      piece.vx *= 0.985
      piece.vy = piece.vy * 0.985 + GRAVITY
      piece.x += piece.vx
      piece.y += piece.vy
      piece.angle += piece.spin
      ctx.save()
      ctx.translate(piece.x, piece.y)
      ctx.rotate(piece.angle)
      ctx.fillStyle = piece.color
      ctx.fillRect(-piece.size / 2, -piece.size / 4, piece.size, piece.size / 2)
      ctx.restore()
    }
    if (elapsed < DURATION_MS) requestAnimationFrame(frame)
    else canvas.remove()
  }
  requestAnimationFrame(frame)
}
