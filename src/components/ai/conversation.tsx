import { ArrowDownIcon } from "lucide-react"
import type { ComponentProps, MutableRefObject, ReactNode } from "react"
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

const BOTTOM_THRESHOLD_PX = 24

export type ConversationContextValue = {
  isNearBottom: boolean
  isNearBottomRef: MutableRefObject<boolean>
  scrollRef: MutableRefObject<HTMLDivElement | null>
  scrollToBottom: (behavior?: ScrollBehavior) => void
}

const ConversationContext = createContext<ConversationContextValue | null>(null)

export type ConversationProps = ComponentProps<"div">

export const Conversation = ({
  children,
  className,
  ...props
}: ConversationProps) => {
  const scrollRef = useRef<HTMLDivElement | null>(null)
  const isNearBottomRef = useRef(true)
  const [isNearBottom, setIsNearBottom] = useState(true)

  const scrollToBottom = useCallback((behavior: ScrollBehavior = "auto") => {
    const element = scrollRef.current
    if (!element) {
      return
    }

    element.scrollTo({ top: element.scrollHeight, behavior })
    isNearBottomRef.current = true
    setIsNearBottom(true)
  }, [])

  useEffect(() => {
    const element = scrollRef.current
    if (!element) {
      return
    }

    let metrics = {
      clientHeight: element.clientHeight,
      scrollHeight: element.scrollHeight,
      scrollTop: element.scrollTop,
    }
    let firstAnimationFrame = 0
    let secondAnimationFrame = 0
    let pendingBottomAnchor: number | null = null

    const updateIsNearBottom = (distanceFromBottom: number) => {
      const nextIsNearBottom = distanceFromBottom <= BOTTOM_THRESHOLD_PX
      isNearBottomRef.current = nextIsNearBottom
      setIsNearBottom(nextIsNearBottom)
    }

    const handleScroll = () => {
      // A viewport resize can emit a scroll event before ResizeObserver runs.
      // Keep the pre-resize metrics until that observer preserves the offset.
      if (
        pendingBottomAnchor !== null ||
        Math.abs(element.clientHeight - metrics.clientHeight) >= 0.5
      ) {
        return
      }

      metrics = {
        clientHeight: element.clientHeight,
        scrollHeight: element.scrollHeight,
        scrollTop: element.scrollTop,
      }
      updateIsNearBottom(
        metrics.scrollHeight - metrics.clientHeight - metrics.scrollTop,
      )
    }

    const viewportObserver = new ResizeObserver(() => {
      pendingBottomAnchor ??= metrics.scrollTop + metrics.clientHeight
      cancelAnimationFrame(firstAnimationFrame)
      cancelAnimationFrame(secondAnimationFrame)
      firstAnimationFrame = requestAnimationFrame(() => {
        secondAnimationFrame = requestAnimationFrame(() => {
          const bottomAnchor = pendingBottomAnchor
          pendingBottomAnchor = null
          if (bottomAnchor === null) {
            return
          }

          element.scrollTop = Math.max(0, bottomAnchor - element.clientHeight)
          metrics = {
            clientHeight: element.clientHeight,
            scrollHeight: element.scrollHeight,
            scrollTop: element.scrollTop,
          }
          updateIsNearBottom(
            metrics.scrollHeight - metrics.clientHeight - metrics.scrollTop,
          )
        })
      })
    })

    handleScroll()
    element.addEventListener("scroll", handleScroll, { passive: true })
    viewportObserver.observe(element)
    return () => {
      cancelAnimationFrame(firstAnimationFrame)
      cancelAnimationFrame(secondAnimationFrame)
      viewportObserver.disconnect()
      element.removeEventListener("scroll", handleScroll)
    }
  }, [])

  const value = useMemo(
    () => ({ isNearBottom, isNearBottomRef, scrollRef, scrollToBottom }),
    [isNearBottom, scrollToBottom],
  )

  return (
    <ConversationContext.Provider value={value}>
      <div
        className={cn("relative min-w-0 flex-1 overflow-hidden", className)}
        role="log"
        {...props}
      >
        {children}
      </div>
    </ConversationContext.Provider>
  )
}

export type ConversationContentProps = ComponentProps<"div"> & {
  followKey?: string | number
  scrollClassName?: string
}

export const ConversationContent = ({
  children,
  className,
  followKey,
  scrollClassName,
  ...props
}: ConversationContentProps) => {
  const { isNearBottomRef, scrollRef, scrollToBottom } = useConversationContext()
  const contentRef = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    if (followKey === undefined) {
      return
    }
    scrollToBottom()
  }, [followKey, scrollToBottom])

  useEffect(() => {
    const content = contentRef.current
    const scrollElement = scrollRef.current
    if (!content || !scrollElement) {
      return
    }

    let previousHeight = content.getBoundingClientRect().height
    const observer = new ResizeObserver(() => {
      const nextHeight = content.getBoundingClientRect().height
      const heightDelta = nextHeight - previousHeight
      previousHeight = nextHeight

      if (!isNearBottomRef.current || Math.abs(heightDelta) < 0.5) {
        return
      }
      scrollElement.scrollTop += heightDelta
    })

    observer.observe(content)
    return () => observer.disconnect()
  }, [isNearBottomRef, scrollRef])

  return (
    <div
      ref={scrollRef}
      className={cn(
        "h-full min-h-0 min-w-0 overflow-x-hidden overflow-y-auto [overflow-anchor:none] [scrollbar-gutter:stable_both-edges]",
        scrollClassName,
      )}
    >
      <div
        ref={contentRef}
        className={cn("flex w-full min-w-0 flex-col gap-8 p-4", className)}
        {...props}
      >
        {children}
      </div>
    </div>
  )
}

export type ConversationEmptyStateProps = ComponentProps<"div"> & {
  title?: string
  description?: string
  icon?: ReactNode
}

export const ConversationEmptyState = ({
  className,
  title = "No messages yet",
  description = "Start a conversation to see messages here",
  icon,
  children,
  ...props
}: ConversationEmptyStateProps) => (
  <div
    className={cn(
      "flex size-full flex-col items-center justify-center gap-3 p-8 text-center",
      className,
    )}
    {...props}
  >
    {children ?? (
      <>
        {icon && <div className="text-muted-foreground">{icon}</div>}
        <div className="space-y-1">
          <h3 className="font-medium text-sm">{title}</h3>
          {description && <p className="text-muted-foreground text-sm">{description}</p>}
        </div>
      </>
    )}
  </div>
)

export type ConversationScrollButtonProps = ComponentProps<typeof Button>

export const ConversationScrollButton = ({
  className,
  ...props
}: ConversationScrollButtonProps) => {
  const { isNearBottom, scrollToBottom } = useConversationContext()

  const handleScrollToBottom = useCallback(() => {
    scrollToBottom("smooth")
  }, [scrollToBottom])

  return (
    !isNearBottom && (
      <Button
        className={cn("absolute bottom-4 left-[50%] translate-x-[-50%] rounded-full", className)}
        onClick={handleScrollToBottom}
        size="icon"
        type="button"
        variant="outline"
        {...props}
      >
        <ArrowDownIcon className="size-4" />
      </Button>
    )
  )
}

export function useConversationContext() {
  const context = useContext(ConversationContext)
  if (!context) {
    throw new Error("Conversation context must be used within Conversation")
  }
  return context
}
