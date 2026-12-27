import {
  ClashConnectionDetailsFreezeBoundary,
  ClashWSFreezeBoundary,
} from '@chimera/interface';
import {
  Outlet,
  RouterContextProvider,
  useMatch,
  useMatches,
  useRouter,
  useRouterState,
} from '@tanstack/react-router';
import {
  AnimatePresence,
  motion,
  PresenceContext,
  usePresence,
  Variants,
} from 'motion/react';
import {
  ComponentProps,
  createContext,
  useContext,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { historyDirection } from './cross-navigation';

type TransitionDirection = 1 | -1;

export function getRouteRenderKey(matchId: string | undefined) {
  if (!matchId) return undefined;

  let hash = 2166136261;
  for (let index = 0; index < matchId.length; index += 1) {
    hash = Math.imul(hash ^ matchId.charCodeAt(index), 16777619);
  }
  return (hash >>> 0).toString(16).padStart(8, '0');
}

// Drive a whole CSS transform on the compositor, as in ref v2.0.1. A
// settled page must drop the transform to preserve fixed descendants.
const directionalSlideVariants = {
  forward: {
    initial: {
      transform: 'translateX(30%)',
      opacity: 0,
    },
    visible: {
      transform: 'translateX(0%)',
      opacity: 1,
      transitionEnd: { transform: 'none' },
    },
    hidden: {
      transform: 'translateX(-30%)',
      opacity: 0,
    },
  },
  backward: {
    initial: {
      transform: 'translateX(-30%)',
      opacity: 0,
    },
    visible: {
      transform: 'translateX(0%)',
      opacity: 1,
      transitionEnd: { transform: 'none' },
    },
    hidden: {
      transform: 'translateX(30%)',
      opacity: 0,
    },
  },
} satisfies Record<'forward' | 'backward', Variants>;

function getDirectionalVariant(direction: TransitionDirection) {
  return direction === 1
    ? directionalSlideVariants.forward
    : directionalSlideVariants.backward;
}

const PageEnteredContext = createContext(true);

/**
 * Whether the routed page, and every page it is nested in, has finished
 * sliding in; true for a page shown without the slide. It turns true once
 * and stays so.
 *
 * A page that mounts a large subtree as it opens makes the slide start late
 * or stutter, however the subtree is split: committing it and laying it out
 * holds the main thread. Such a subtree mounts once the page has entered
 * instead.
 */
export function usePageEntered() {
  return useContext(PageEnteredContext);
}

export type AnimatedOutletProps = ComponentProps<typeof motion.div> & {
  /**
   * Wraps the routed page, for example in a provider of the parent layout's
   * context. A leaving page keeps the wrapper it had when it started leaving,
   * so a value given here does not change, nor re-render it, during the slide.
   */
  renderOutlet?: (outlet: ReactNode) => ReactNode;
};

export function AnimatedOutlet({
  ref,
  renderOutlet,
  onAnimationComplete,
  ...props
}: AnimatedOutletProps) {
  const [isPresent, safeToRemove] = usePresence();
  const presence = useContext(PresenceContext);
  const [slidIn, setSlidIn] = useState(
    presence === null || presence.initial === false || props.initial === false,
  );
  const entered = usePageEntered() && slidIn;
  const renderOutletRef = useRef(renderOutlet);
  if (isPresent) renderOutletRef.current = renderOutlet;

  const matches = useMatches();
  const prevMatches = useRef(matches);

  const router = useRouter();
  // Match ref: freeze the state that belonged to the leaving page, not the
  // already-committed destination route (its location and match IDs differ).
  const prevState = useRef(router.state);

  // Frozen router for the exit animation, created once when isPresent becomes false
  const frozenRouterRef = useRef<typeof router | null>(null);

  let renderedRouter = router;

  if (isPresent) {
    prevMatches.current = matches;
    prevState.current = router.state;
    frozenRouterRef.current = null;
  } else {
    if (!frozenRouterRef.current) {
      // The leaving page's matches and the router state it last rendered.
      // The router sets the next location as it starts loading and commits
      // the matches after, so the location they were resolved for is the
      // page's.
      const frozenMatches = prevMatches.current;
      const { resolvedLocation, location } = prevState.current;
      const frozenState = {
        ...prevState.current,
        location: resolvedLocation ?? location,
        matches: frozenMatches,
      };

      // Helper: create a static frozen store for the exit animation.
      // useSelector (@tanstack/react-store) needs .get() and .subscribe(); a
      // no-op unsubscribe means the frozen store never triggers re-renders.
      // Use function syntax to avoid <T> being parsed as JSX in .tsx files.
      function frozenStore<T>(value: T) {
        return {
          state: value,
          get: () => value,
          subscribe: () => ({ unsubscribe: () => {} }),
        };
      }

      // The router keys its match stores by route id: <Outlet> renders the
      // route after its own in `ids`, and <Match> and useMatch read
      // `getMatchStore(routeId)`. Each store the leaving page can read is
      // replaced with its value from when the page started leaving.
      const byRoute = new Map<string, ReturnType<typeof frozenStore>>(
        frozenMatches.map((match) => [match.routeId, frozenStore(match)]),
      );
      const value = (store: unknown) => ({ value: store, configurable: true });
      const fakeStores = Object.create(router.stores, {
        ids: value(frozenStore(frozenMatches.map((match) => match.routeId))),
        matches: value(frozenStore(frozenMatches)),
        byRoute: value(byRoute),
        getMatchStore: value(
          (routeId: string) => byRoute.get(routeId) ?? frozenStore(undefined),
        ),
        status: value(frozenStore(frozenState.status)),
        location: value(frozenStore(frozenState.location)),
        resolvedLocation: value(frozenStore(frozenState.resolvedLocation)),
        __store: value(frozenStore(frozenState)),
      });

      // A router that delegates everything to the real one but its stores and state
      const fakeRouter = Object.create(router, {
        stores: value(fakeStores),
        state: { get: () => frozenState, configurable: true },
      });

      frozenRouterRef.current = fakeRouter;
    }

    // force type safety
    renderedRouter = frozenRouterRef.current!;
  }

  return (
    <motion.div
      ref={ref}
      {...props}
      onAnimationComplete={(definition) => {
        // An outgoing route may keep nested Motion descendants mounted under
        // its frozen router. Release its own presence registration once its
        // actual slide-out completes, rather than leaving a fully hidden old
        // route (and its duplicate profile cards) mounted indefinitely.
        if (definition === 'visible') setSlidIn(true);
        if (!isPresent && definition === 'hidden') {
          safeToRemove?.();
        }
        onAnimationComplete?.(definition);
      }}
      data-route-present={isPresent ? 'true' : 'false'}
    >
      <RouterContextProvider router={renderedRouter}>
        {/* The outer page owns the route slide. Do not register its nested
            motion cards with that same exit barrier: a frozen leaving route
            can keep an already-hidden page alive after the slide finishes.
            Inner AnimatePresence instances still manage their own children. */}
        <PresenceContext value={null}>
          <PageEnteredContext value={entered}>
            <ClashWSFreezeBoundary frozen={!isPresent}>
              <ClashConnectionDetailsFreezeBoundary frozen={!isPresent}>
                {renderOutletRef.current ? (
                  renderOutletRef.current(<Outlet />)
                ) : (
                  <Outlet />
                )}
              </ClashConnectionDetailsFreezeBoundary>
            </ClashWSFreezeBoundary>
          </PageEnteredContext>
        </PresenceContext>
      </RouterContextProvider>
    </motion.div>
  );
}

export function AnimatedOutletPreset(props: AnimatedOutletProps) {
  const matches = useMatches();
  const match = useMatch({ strict: false });
  const pathname = useRouterState({
    select: (state) => state.location.pathname,
  });
  const historyIndex = useRouterState({
    select: (state) => state.location.state.__TSR_index,
  });
  const nextMatchIndex = matches.findIndex((d) => d.id === match.id) + 1;
  const nextMatch = matches[nextMatchIndex];

  const id = nextMatch ? nextMatch.id : '';
  const prevPathRef = useRef(pathname);
  const prevHistoryIndexRef = useRef(historyIndex);
  const directionRef = useRef<TransitionDirection>(1);

  if (prevPathRef.current !== pathname) {
    const prevPath = prevPathRef.current;
    const nextPath = pathname;

    if (historyDirection(prevHistoryIndexRef.current, historyIndex) === -1) {
      directionRef.current = -1;
    } else if (nextPath.startsWith(`${prevPath}/`)) {
      directionRef.current = 1;
    } else if (prevPath.startsWith(`${nextPath}/`)) {
      directionRef.current = -1;
    } else {
      // Non-ancestor navigation (including sibling routes) uses forward animation.
      directionRef.current = 1;
    }

    prevPathRef.current = pathname;
  }

  prevHistoryIndexRef.current = historyIndex;
  const direction = directionRef.current;
  const selectedVariants = getDirectionalVariant(direction);

  return (
    <AnimatePresence mode="popLayout" initial={false} custom={direction}>
      <AnimatedOutlet
        key={id}
        custom={direction}
        initial="initial"
        animate="visible"
        exit="hidden"
        variants={{
          initial: (customDirection: TransitionDirection) =>
            getDirectionalVariant(customDirection).initial,
          visible: selectedVariants.visible,
          hidden: (customDirection: TransitionDirection) =>
            getDirectionalVariant(customDirection).hidden,
        }}
        transition={{
          type: 'spring',
          bounce: 0.1,
          duration: 0.35,
        }}
        {...props}
        data-route-id={nextMatch?.routeId}
        data-route-key={getRouteRenderKey(nextMatch?.id)}
      />
    </AnimatePresence>
  );
}
