package com.example.sample

data class User(val id: Long, val name: String)

class UserRepository {
    private val users = mutableListOf<User>()

    fun add(user: User) {
        users.add(user)
    }

    fun find(id: Long): User? = users.find { it.id == id }
}
