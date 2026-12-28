# The nearest floor on the list that the car can still stop at. One it has begun to stop at stays.
scoreboard players operation #l_reach arnis = #l_y arnis
scoreboard players add #l_reach arnis 6000
scoreboard players operation #l_goal arnis = @s arnis.lift_y
execute as @e[type=marker,tag=arnis.lift_floor,scores={arnis.lift_q=1}] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_y >= #l_reach arnis run scoreboard players operation #l_goal arnis < @s arnis.lift_y
scoreboard players operation @s arnis.lift_y = #l_goal arnis
scoreboard players operation #l_left arnis = #l_goal arnis
scoreboard players operation #l_left arnis -= #l_y arnis
function arnis:lift_jp/lift
# The speeds levitation II and 0 settle at. The ticks the screen takes to follow a teleport
# start and stop the car as softly as levitation starts and stops its riders.
execute if score #l_left arnis matches 4001.. run scoreboard players add #l_y arnis 1361
execute if score #l_left arnis matches ..4000 run scoreboard players add #l_y arnis 454
execute if score #l_y arnis >= #l_goal arnis run return run function arnis:lift_jp/reach
function arnis:lift_jp/put
